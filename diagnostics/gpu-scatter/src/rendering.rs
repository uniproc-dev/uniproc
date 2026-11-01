use super::*;
use windows_canvas::{ColorF, Ellipse, Paint, Vector2};

unsafe fn compile(entry: windows_core::PCSTR, profile: windows_core::PCSTR) -> Result<ID3D10Blob> {
    let source = include_bytes!("../render.hlsl");
    let mut code = None;
    let mut errors = None;
    let result = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            s!("render.hlsl"),
            None,
            None,
            entry,
            profile,
            1 << 15,
            0,
            &mut code,
            &mut errors,
        )
    };
    if let Some(errors) = errors {
        let text = unsafe {
            std::slice::from_raw_parts(
                errors.GetBufferPointer().cast::<u8>(),
                errors.GetBufferSize(),
            )
        };
        eprintln!("{}", String::from_utf8_lossy(text));
    }
    result.ok()?;
    Ok(code.unwrap())
}

unsafe fn pixels(
    context: &ID3D11DeviceContext,
    texture: &ID3D11Texture2D,
    staging: &ID3D11Texture2D,
) -> Result<Vec<u8>> {
    unsafe {
        context.CopyResource(staging, texture);
    }
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe {
        context
            .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .ok()?;
    }
    let mut bytes = Vec::with_capacity(1000 * 300 * 4);
    for y in 0..300usize {
        bytes.extend_from_slice(unsafe {
            std::slice::from_raw_parts(
                mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize),
                4000,
            )
        });
    }
    unsafe {
        context.Unmap(staging, 0);
    }
    Ok(bytes)
}

pub unsafe fn run(
    gpu: &GpuDevice,
    device: &ID3D11Device,
    context: &ID3D11DeviceContext,
    queries: &Queries,
    input: &ID3D11ShaderResourceView,
    constant: &ID3D11Buffer,
    coordinates: &[[f32; 2]],
) -> Result<Vec<serde_json::Value>> {
    let count = coordinates.len();
    let target = gpu.create_render_target(1000, 300)?;
    let geometry_mode = std::env::var("GPU_PROBE_GEOMETRY").unwrap_or_else(|_| "none".into());
    let chunk = if geometry_mode == "single" {
        count
    } else {
        std::env::var("GPU_PROBE_CHUNK")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(256)
    };
    ensure!(
        chunk > 0 && count > 0,
        "point count and chunk size must be positive"
    );
    let mut geometries = Vec::new();
    let built = Instant::now();
    eprintln!("GEOMETRY_BEGIN count={count}");
    let factory: ID2D1Factory1 = gpu.d2d_factory().cast()?;
    for coordinates in coordinates
        .chunks(chunk)
        .filter(|_| geometry_mode != "none")
    {
        let geometry = unsafe { factory.CreatePathGeometry()? };
        let sink = unsafe { geometry.Open()? };
        unsafe {
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        }
        for &[x, y] in coordinates {
            unsafe {
                sink.BeginFigure(Vector2::new(x + 2.5, y), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: Vector2::new(x - 2.5, y),
                    size: D2D_SIZE_F {
                        width: 2.5,
                        height: 2.5,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: Vector2::new(x + 2.5, y),
                    size: D2D_SIZE_F {
                        width: 2.5,
                        height: 2.5,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
        }
        unsafe {
            sink.Close().ok()?;
        }
        geometries.push(geometry);
    }
    let geometry_ms = built.elapsed().as_secs_f64() * 1000.0;
    eprintln!("GEOMETRY_END count={count} ms={geometry_ms}");
    let built = Instant::now();
    let mut realizations = Vec::new();
    target.draw(|session| {
        let context: ID2D1DeviceContext1 = session.raw().cast()?;
        for geometry in &geometries {
            realizations.push(unsafe { context.CreateFilledGeometryRealization(geometry, 0.1)? });
        }
        Ok(())
    })?;
    let realization_ms = built.elapsed().as_secs_f64() * 1000.0;
    eprintln!("REALIZATION_END count={count} ms={realization_ms}");
    let desc = D3D11_TEXTURE2D_DESC {
        Width: 1000,
        Height: 300,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_RENDER_TARGET as u32,
        ..Default::default()
    };
    let mut texture = None;
    unsafe {
        device
            .CreateTexture2D(&desc, None, Some(&mut texture))
            .ok()?;
    }
    let texture = texture.unwrap();
    let mut staging = None;
    let staging_desc = D3D11_TEXTURE2D_DESC {
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ as u32,
        ..desc
    };
    unsafe {
        device
            .CreateTexture2D(&staging_desc, None, Some(&mut staging))
            .ok()?;
    }
    let staging = staging.unwrap();
    let mut rtv = None;
    unsafe {
        device
            .CreateRenderTargetView(&texture, None, Some(&mut rtv))
            .ok()?;
    }
    let rtv = rtv.unwrap();
    let vs = unsafe { compile(s!("vs_main"), s!("vs_5_0"))? };
    let ps = unsafe { compile(s!("ps_main"), s!("ps_5_0"))? };
    let mut vertex = None;
    let mut pixel = None;
    unsafe {
        device
            .CreateVertexShader(
                std::slice::from_raw_parts(vs.GetBufferPointer().cast::<u8>(), vs.GetBufferSize()),
                None,
                Some(&mut vertex),
            )
            .ok()?;
        device
            .CreatePixelShader(
                std::slice::from_raw_parts(ps.GetBufferPointer().cast::<u8>(), ps.GetBufferSize()),
                None,
                Some(&mut pixel),
            )
            .ok()?;
    }
    let mut rasterizer = None;
    unsafe {
        device
            .CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut rasterizer),
            )
            .ok()?;
    }
    let mut results = Vec::new();
    let mut d2d_pixels = Vec::new();
    for mode in [
        "d2d_individual_aliased",
        "d2d_path_cached",
        "d2d_realization_cached",
        "gpu_instanced_aliased",
    ]
    .into_iter()
    .filter(|mode| match *mode {
        "d2d_path_cached" => geometry_mode == "single",
        "d2d_realization_cached" => geometry_mode != "none",
        _ => true,
    }) {
        eprintln!("RENDER_BEGIN count={count} mode={mode}");
        let mut submit = Vec::new();
        let mut gpu_time = Vec::new();
        let mut wall = Vec::new();
        for pass in 0..REPEATS + 5 {
            let started = Instant::now();
            unsafe {
                context.Begin(&queries.disjoint);
                context.End(&queries.begin);
            }
            if mode.starts_with("d2d_") {
                target.draw(|session| {
                    unsafe {
                        session
                            .raw()
                            .cast::<ID2D1RenderTarget>()?
                            .SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                    }
                    session.clear(ColorF::TRANSPARENT);
                    let brush = session.create_solid_brush(ColorF::rgb(0.2, 0.7, 1.0))?;
                    if mode == "d2d_individual_aliased" {
                        for &[x, y] in coordinates {
                            session.fill_ellipse(
                                &Ellipse {
                                    center: Vector2::new(x, y),
                                    radius_x: 2.5,
                                    radius_y: 2.5,
                                },
                                &brush,
                            );
                        }
                    } else {
                        let brush: ID2D1Brush = brush.as_raw_brush().cast()?;
                        if mode == "d2d_path_cached" {
                            let context: ID2D1RenderTarget = session.raw().cast()?;
                            for geometry in &geometries {
                                unsafe {
                                    context.FillGeometry(geometry, &brush, None);
                                }
                            }
                        } else {
                            let context: ID2D1DeviceContext1 = session.raw().cast()?;
                            for realization in &realizations {
                                unsafe {
                                    context.DrawGeometryRealization(realization, &brush);
                                }
                            }
                        }
                    }
                    Ok(())
                })?;
            } else {
                unsafe {
                    context.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                    context.ClearRenderTargetView(&rtv, &[0.0; 4]);
                    context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                        Width: 1000.0,
                        Height: 300.0,
                        MaxDepth: 1.0,
                        ..Default::default()
                    }]));
                    context.RSSetState(rasterizer.as_ref());
                    context.IASetInputLayout(None);
                    context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY(
                        D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
                    ));
                    context.VSSetShader(vertex.as_ref(), None);
                    context.PSSetShader(pixel.as_ref(), None);
                    context.GSSetShader(None, None);
                    context.VSSetShaderResources(0, Some(&[Some(input.clone())]));
                    context.VSSetConstantBuffers(0, Some(&[Some(constant.clone())]));
                    context.DrawInstanced(6, count as u32, 0, 0);
                }
            }
            let submit_ms = started.elapsed().as_secs_f64() * 1000.0;
            let gpu_ms = unsafe { queries.finish(context)? };
            let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
            if pass >= 5 {
                submit.push(submit_ms);
                gpu_time.push(gpu_ms);
                wall.push(wall_ms);
            }
        }
        let mut agreement = 1.0;
        if mode == "d2d_individual_aliased" {
            d2d_pixels = target.read_pixels()?;
        } else {
            let image = if mode.starts_with("d2d_") {
                target.read_pixels()?
            } else {
                unsafe { pixels(context, &texture, &staging)? }
            };
            let (mut intersection, mut union) = (0usize, 0usize);
            for (a, b) in image.chunks_exact(4).zip(d2d_pixels.chunks_exact(4)) {
                let (a, b) = (a[3] != 0, b[3] != 0);
                intersection += usize::from(a && b);
                union += usize::from(a || b);
            }
            agreement = intersection as f64 / union as f64;
            ensure!(
                union > 0 && agreement > 0.95,
                "rendered masks disagree: {agreement}"
            );
            println!("RENDER_VALIDATION count={count} occupied_iou={agreement}");
        }
        let result = serde_json::json!({"kind":"render","count":count,"mode":mode,"submit_ms":median(submit.clone()),
            "gpu_ms":median(gpu_time.clone()),"wall_ms":median(wall.clone()),"samples":REPEATS,
            "submit_samples_ms":submit,"gpu_samples_ms":gpu_time,"wall_samples_ms":wall,
            "mask_iou":agreement,"geometry_mode":geometry_mode,"chunk_size":chunk,
            "geometry_build_ms":geometry_ms,"realization_build_ms":realization_ms});
        println!("{result}");
        results.push(result);
    }
    unsafe {
        context.VSSetShaderResources(0, Some(&[None]));
        context.OMSetRenderTargets(None, None);
    }
    Ok(results)
}
