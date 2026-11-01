use anyhow::{Result, ensure};
use std::time::{Duration, Instant};
use windows_canvas::GpuDevice;
use windows_core::{Interface, s};

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::all
)]
mod c {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}
use c::*;
mod rendering;

const START: u64 = 134_000_000_000_000_000;
const SPAN: u64 = 36_000_000_000;
const REPEATS: usize = 25;

fn points(count: usize) -> Vec<[u32; 4]> {
    let spread = std::env::var("GPU_PROBE_DISTRIBUTION").is_ok_and(|value| value == "spread");
    (0..count)
        .map(|index| {
            let at = START + index as u64 * SPAN / count as u64;
            let duration = if spread {
                let mut hash = (index as u64).wrapping_add(0x9e3779b97f4a7c15);
                hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                hash = (hash ^ (hash >> 27)).wrapping_mul(0x94d049bb133111eb);
                hash ^= hash >> 31;
                (1_000_000.0 * 36_000.0f64.powf((hash >> 11) as f64 / (1u64 << 53) as f64)) as u64
            } else {
                1_000_000 + (index as u64 * 7919 % SPAN)
            };
            [
                at as u32,
                (at >> 32) as u32,
                duration as u32,
                (duration >> 32) as u32,
            ]
        })
        .collect()
}

#[inline(never)]
fn cpu_transform(points: &[[u32; 4]], result: &mut [[f32; 2]]) {
    let inverse = 1.0 / SPAN as f32;
    let minimum = 0.1f32.log2();
    let log_span = 1.0 / (3600.0f32.log2() - minimum);
    for (point, result) in points.iter().zip(result) {
        let at = (u64::from(point[1]) << 32 | u64::from(point[0])) - START;
        let duration = (u64::from(point[3]) << 32 | u64::from(point[2])) as f32 * 1e-7;
        *result = [
            at as f32 * inverse * 1000.0,
            300.0 * (1.0 - (duration.max(0.1).log2() - minimum) * log_span),
        ];
    }
}

unsafe fn buffer(
    device: &ID3D11Device,
    size: usize,
    stride: u32,
    bind: u32,
    staging: bool,
    data: Option<*const std::ffi::c_void>,
) -> Result<ID3D11Buffer> {
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: size as u32,
        Usage: if staging {
            D3D11_USAGE_STAGING
        } else {
            D3D11_USAGE_DEFAULT
        },
        BindFlags: bind,
        CPUAccessFlags: if staging {
            D3D11_CPU_ACCESS_READ as u32
        } else {
            0
        },
        MiscFlags: if stride > 0 && !staging {
            D3D11_RESOURCE_MISC_BUFFER_STRUCTURED as u32
        } else {
            0
        },
        StructureByteStride: if staging { 0 } else { stride },
    };
    let data = data.map(|pointer| D3D11_SUBRESOURCE_DATA {
        pSysMem: pointer,
        ..Default::default()
    });
    let mut result = None;
    unsafe {
        device
            .CreateBuffer(
                &desc,
                data.as_ref().map(|data| data as *const _),
                Some(&mut result),
            )
            .ok()?;
    }
    Ok(result.unwrap())
}

struct Queries {
    begin: ID3D11Query,
    end: ID3D11Query,
    disjoint: ID3D11Query,
}

impl Queries {
    unsafe fn new(device: &ID3D11Device) -> Result<Self> {
        let create = |kind| -> Result<ID3D11Query> {
            let mut query = None;
            unsafe {
                device
                    .CreateQuery(
                        &D3D11_QUERY_DESC {
                            Query: kind,
                            MiscFlags: 0,
                        },
                        Some(&mut query),
                    )
                    .ok()?;
            }
            Ok(query.unwrap())
        };
        Ok(Self {
            begin: create(D3D11_QUERY_TIMESTAMP)?,
            end: create(D3D11_QUERY_TIMESTAMP)?,
            disjoint: create(D3D11_QUERY_TIMESTAMP_DISJOINT)?,
        })
    }

    unsafe fn finish(&self, context: &ID3D11DeviceContext) -> Result<f64> {
        unsafe {
            context.End(&self.end);
            context.End(&self.disjoint);
            context.Flush();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut frequency = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
        loop {
            let status = unsafe {
                context.GetData(
                    &self.disjoint,
                    Some((&mut frequency as *mut D3D11_QUERY_DATA_TIMESTAMP_DISJOINT).cast()),
                    std::mem::size_of_val(&frequency) as u32,
                    0,
                )
            };
            status.ok()?;
            if status.0 == 0 {
                break;
            }
            ensure!(Instant::now() < deadline, "GPU timestamp timeout");
            std::hint::spin_loop();
        }
        ensure!(
            frequency.Frequency > 0 && !frequency.Disjoint.as_bool(),
            "GPU timestamp interval was disjoint"
        );
        let read = |query: &ID3D11Query| -> Result<u64> {
            let mut value = 0u64;
            loop {
                let status =
                    unsafe { context.GetData(query, Some((&mut value as *mut u64).cast()), 8, 0) };
                status.ok()?;
                if status.0 == 0 {
                    return Ok(value);
                }
                ensure!(Instant::now() < deadline, "GPU timestamp timeout");
                std::hint::spin_loop();
            }
        };
        Ok((read(&self.end)? - read(&self.begin)?) as f64 * 1000.0 / frequency.Frequency as f64)
    }
}

unsafe fn readback(
    context: &ID3D11DeviceContext,
    source: &ID3D11Buffer,
    staging: &ID3D11Buffer,
    count: usize,
) -> Result<Vec<[f32; 2]>> {
    unsafe {
        context.CopyResource(staging, source);
    }
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe {
        context
            .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .ok()?;
    }
    let result =
        unsafe { std::slice::from_raw_parts(mapped.pData.cast::<[f32; 2]>(), count) }.to_vec();
    unsafe {
        context.Unmap(staging, 0);
    }
    Ok(result)
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn main() -> Result<()> {
    let phase = std::env::var("GPU_PROBE_PHASE").unwrap_or_else(|_| "all".into());
    let maximum = std::env::var("GPU_PROBE_MAX")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1_000_000);
    let gpu = GpuDevice::new()?;
    let device: ID3D11Device = gpu.d3d_device().cast()?;
    let context = unsafe { device.GetImmediateContext()? };
    let dxgi: IDXGIDevice = device.cast()?;
    let mut adapter = DXGI_ADAPTER_DESC::default();
    unsafe {
        dxgi.GetAdapter()?.GetDesc(&mut adapter).ok()?;
    }
    let end = adapter
        .Description
        .iter()
        .position(|&value| value == 0)
        .unwrap_or(adapter.Description.len());
    let name = String::from_utf16_lossy(&adapter.Description[..end]);
    println!("GPU: {name}");
    let source = include_bytes!("../transform.hlsl");
    let mut bytecode = None;
    let mut errors = None;
    let compiled = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            s!("transform.hlsl"),
            None,
            None,
            s!("main"),
            s!("cs_5_0"),
            1 << 15,
            0,
            &mut bytecode,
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
    compiled.ok()?;
    let bytecode = bytecode.unwrap();
    let bytes = unsafe {
        std::slice::from_raw_parts(
            bytecode.GetBufferPointer().cast::<u8>(),
            bytecode.GetBufferSize(),
        )
    };
    let mut shader = None;
    unsafe {
        device
            .CreateComputeShader(bytes, None, Some(&mut shader))
            .ok()?;
    }
    let shader = shader.unwrap();
    let queries = unsafe { Queries::new(&device)? };
    let mut results = Vec::new();
    let counts =
        std::env::var("GPU_PROBE_COUNTS").unwrap_or_else(|_| "10000,100000,1000000".into());
    for count in counts
        .split(',')
        .map(str::parse::<usize>)
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|&count| count <= maximum)
    {
        let points = points(count);
        let mut expected = vec![[0.0f32; 2]; count];
        let input = unsafe {
            buffer(
                &device,
                count * 16,
                16,
                D3D11_BIND_SHADER_RESOURCE as u32,
                false,
                Some(points.as_ptr().cast()),
            )?
        };
        let output = unsafe {
            buffer(
                &device,
                count * 8,
                8,
                D3D11_BIND_UNORDERED_ACCESS as u32,
                false,
                None,
            )?
        };
        let staging = unsafe { buffer(&device, count * 8, 0, 0, true, None)? };
        let constants = [
            count as u32,
            START as u32,
            (START >> 32) as u32,
            (1.0 / SPAN as f32).to_bits(),
            1000.0f32.to_bits(),
            300.0f32.to_bits(),
            0.1f32.log2().to_bits(),
            (1.0 / (3600.0f32.log2() - 0.1f32.log2())).to_bits(),
        ];
        let constant = unsafe {
            buffer(
                &device,
                32,
                0,
                D3D11_BIND_CONSTANT_BUFFER as u32,
                false,
                Some(constants.as_ptr().cast()),
            )?
        };
        let mut srv = None;
        let mut uav = None;
        unsafe {
            device
                .CreateShaderResourceView(&input, None, Some(&mut srv))
                .ok()?;
            device
                .CreateUnorderedAccessView(&output, None, Some(&mut uav))
                .ok()?;
            context.CSSetShader(&shader, None);
            context.CSSetShaderResources(0, Some(&[srv.clone()]));
            context.CSSetUnorderedAccessViews(0, 1, Some(&uav), None);
            context.CSSetConstantBuffers(0, Some(&[Some(constant.clone())]));
        }
        let mut cpu = Vec::new();
        for pass in 0..REPEATS + 5 {
            let started = Instant::now();
            cpu_transform(std::hint::black_box(&points), &mut expected);
            std::hint::black_box(&expected);
            if pass >= 5 {
                cpu.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        for mode in ["resident", "upload_1pct", "upload", "upload_readback"]
            .into_iter()
            .filter(|_| phase != "render")
        {
            let mut gpu_times = Vec::new();
            let mut wall_times = Vec::new();
            let mut max_error = 0.0f32;
            for pass in 0..REPEATS + 5 {
                let started = Instant::now();
                unsafe {
                    context.Begin(&queries.disjoint);
                    context.End(&queries.begin);
                    if mode == "upload_1pct" {
                        let region = D3D11_BOX {
                            left: 0,
                            right: (count / 100 * 16) as u32,
                            top: 0,
                            bottom: 1,
                            front: 0,
                            back: 1,
                        };
                        context.UpdateSubresource(
                            &input,
                            0,
                            Some(&region),
                            points.as_ptr().cast(),
                            0,
                            0,
                        );
                    } else if mode != "resident" {
                        context.UpdateSubresource(&input, 0, None, points.as_ptr().cast(), 0, 0);
                    }
                    context.Dispatch((count as u32).div_ceil(256), 1, 1);
                }
                let gpu_ms = unsafe { queries.finish(&context)? };
                if mode == "upload_readback" {
                    std::hint::black_box(unsafe { readback(&context, &output, &staging, count)? });
                }
                let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
                if pass >= 5 {
                    gpu_times.push(gpu_ms);
                    wall_times.push(wall_ms);
                }
            }
            let actual = unsafe { readback(&context, &output, &staging, count)? };
            for (actual, expected) in actual.iter().flatten().zip(expected.iter().flatten()) {
                ensure!(actual.is_finite(), "nonfinite GPU result");
                max_error = max_error.max((actual - expected).abs());
            }
            ensure!(max_error < 0.02, "GPU mismatch: {max_error} pixels");
            let result = serde_json::json!({"count":count,"mode":mode,"cpu_ms":median(cpu.clone()),
                "gpu_ms":median(gpu_times.clone()),"wall_ms":median(wall_times.clone()),
                "cpu_samples_ms":cpu,"gpu_samples_ms":gpu_times,"wall_samples_ms":wall_times,
                "max_error_px":max_error,"samples":REPEATS});
            println!("{result}");
            results.push(result);
        }
        unsafe {
            context.CSSetShaderResources(0, Some(&[None]));
            context.CSSetUnorderedAccessViews(0, 1, Some(&None), None);
        }
        if count <= 100_000 && phase != "compute" {
            results.extend(unsafe {
                rendering::run(
                    &gpu,
                    &device,
                    &context,
                    &queries,
                    srv.as_ref().unwrap(),
                    &constant,
                    &expected,
                )?
            });
        }
    }
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "compute-results.json".into());
    std::fs::write(
        path,
        serde_json::to_vec_pretty(&serde_json::json!({"adapter":name,"results":results,
        "distribution":std::env::var("GPU_PROBE_DISTRIBUTION").unwrap_or_else(|_| "correlated".into()),
        "profile":"release","warmups":5,"surface":[1000,300],"packed_input_bytes":16}))?,
    )?;
    Ok(())
}
