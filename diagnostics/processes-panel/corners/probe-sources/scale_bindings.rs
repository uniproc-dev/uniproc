pub mod Microsoft {
    pub mod UI {
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub struct WindowId {
            pub value: u64,
        }
        impl windows_core::imp::TypeKind for WindowId {
            type TypeKind = windows_core::imp::CopyType;
        }
        impl windows_core::RuntimeType for WindowId {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(b"struct(Microsoft.UI.WindowId;u8)");
        }
        pub mod Content {
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct DesktopChildSiteBridge(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                DesktopChildSiteBridge,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            windows_core::imp::required_hierarchy!(DesktopChildSiteBridge, DesktopSiteBridge);
            impl windows_core::RuntimeType for DesktopChildSiteBridge {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IDesktopChildSiteBridge>();
            }
            unsafe impl windows_core::Interface for DesktopChildSiteBridge {
                type Vtable = <IDesktopChildSiteBridge as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID =
                    <IDesktopChildSiteBridge as windows_core::Interface>::IID;
            }
            impl core::ops::Deref for DesktopChildSiteBridge {
                type Target = IDesktopChildSiteBridge;
                fn deref(&self) -> &Self::Target {
                    unsafe { core::mem::transmute(self) }
                }
            }
            impl windows_core::RuntimeName for DesktopChildSiteBridge {
                const NAME: &'static str = "Microsoft.UI.Content.DesktopChildSiteBridge";
            }
            unsafe impl Send for DesktopChildSiteBridge {}
            unsafe impl Sync for DesktopChildSiteBridge {}
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct DesktopSiteBridge(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                DesktopSiteBridge,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            windows_core::imp::required_hierarchy!(DesktopSiteBridge, IContentSiteBridge);
            impl windows_core::RuntimeType for DesktopSiteBridge {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IDesktopSiteBridge>();
            }
            unsafe impl windows_core::Interface for DesktopSiteBridge {
                type Vtable = <IDesktopSiteBridge as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID =
                    <IDesktopSiteBridge as windows_core::Interface>::IID;
            }
            impl core::ops::Deref for DesktopSiteBridge {
                type Target = IDesktopSiteBridge;
                fn deref(&self) -> &Self::Target {
                    unsafe { core::mem::transmute(self) }
                }
            }
            impl windows_core::RuntimeName for DesktopSiteBridge {
                const NAME: &'static str = "Microsoft.UI.Content.DesktopSiteBridge";
            }
            unsafe impl Send for DesktopSiteBridge {}
            unsafe impl Sync for DesktopSiteBridge {}
            windows_core::imp::define_interface!(
                IContentSiteBridge,
                IContentSiteBridge_Vtbl,
                0xfaaab99e_a42b_549c_92df_3b6d6e1e368b
            );
            impl windows_core::RuntimeType for IContentSiteBridge {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            windows_core::imp::interface_hierarchy!(
                IContentSiteBridge,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            impl IContentSiteBridge {
                pub(crate) fn OverrideScale(&self) -> windows_core::Result<f32> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).OverrideScale)(
                            windows_core::Interface::as_raw(self),
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
                pub(crate) fn SetOverrideScale(&self, value: f32) -> windows_core::Result<()> {
                    unsafe {
                        (windows_core::Interface::vtable(self).SetOverrideScale)(
                            windows_core::Interface::as_raw(self),
                            value,
                        )
                        .ok()
                    }
                }
            }
            impl windows_core::RuntimeName for IContentSiteBridge {
                const NAME: &'static str = "Microsoft.UI.Content.IContentSiteBridge";
            }
            #[repr(C)]
            pub struct IContentSiteBridge_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                DispatcherQueue: usize,
                LayoutDirectionOverride: usize,
                SetLayoutDirectionOverride: usize,
                pub OverrideScale: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut f32,
                )
                    -> windows_core::HRESULT,
                pub SetOverrideScale:
                    unsafe extern "system" fn(*mut core::ffi::c_void, f32) -> windows_core::HRESULT,
            }
            windows_core::imp::define_interface!(
                IDesktopChildSiteBridge,
                IDesktopChildSiteBridge_Vtbl,
                0xb2f2ff7b_1825_51b0_b80b_7599889c569f
            );
            impl windows_core::RuntimeType for IDesktopChildSiteBridge {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            #[repr(C)]
            pub struct IDesktopChildSiteBridge_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IDesktopSiteBridge,
                IDesktopSiteBridge_Vtbl,
                0xf0ae8750_905c_50a2_8a12_4545c6245bb4
            );
            impl windows_core::RuntimeType for IDesktopSiteBridge {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            impl IDesktopSiteBridge {
                pub(crate) fn MoveAndResize(
                    &self,
                    rect: super::super::super::Windows::Graphics::RectInt32,
                ) -> windows_core::Result<()> {
                    unsafe {
                        (windows_core::Interface::vtable(self).MoveAndResize)(
                            windows_core::Interface::as_raw(self),
                            rect,
                        )
                        .ok()
                    }
                }
                pub(crate) fn Show(&self) -> windows_core::Result<()> {
                    unsafe {
                        (windows_core::Interface::vtable(self).Show)(
                            windows_core::Interface::as_raw(self),
                        )
                        .ok()
                    }
                }
            }
            #[repr(C)]
            pub struct IDesktopSiteBridge_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                IsEnabled: usize,
                IsVisible: usize,
                WindowId: usize,
                Connect: usize,
                Disable: usize,
                Enable: usize,
                Hide: usize,
                pub MoveAndResize: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    super::super::super::Windows::Graphics::RectInt32,
                )
                    -> windows_core::HRESULT,
                MoveInZOrderAtBottom: usize,
                MoveInZOrderAtTop: usize,
                MoveInZOrderBelow: usize,
                pub Show:
                    unsafe extern "system" fn(*mut core::ffi::c_void) -> windows_core::HRESULT,
            }
        }
        pub mod Windowing {
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct AppWindow(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                AppWindow,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            impl windows_core::RuntimeType for AppWindow {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IAppWindow>();
            }
            unsafe impl windows_core::Interface for AppWindow {
                type Vtable = <IAppWindow as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IAppWindow as windows_core::Interface>::IID;
            }
            impl core::ops::Deref for AppWindow {
                type Target = IAppWindow;
                fn deref(&self) -> &Self::Target {
                    unsafe { core::mem::transmute(self) }
                }
            }
            impl windows_core::RuntimeName for AppWindow {
                const NAME: &'static str = "Microsoft.UI.Windowing.AppWindow";
            }
            unsafe impl Send for AppWindow {}
            unsafe impl Sync for AppWindow {}
            windows_core::imp::define_interface!(
                IAppWindow,
                IAppWindow_Vtbl,
                0xcfa788b3_643b_5c5e_ad4e_321d48a82acd
            );
            impl windows_core::RuntimeType for IAppWindow {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            impl IAppWindow {
                pub(crate) fn Id(&self) -> windows_core::Result<super::WindowId> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).Id)(
                            windows_core::Interface::as_raw(self),
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
            }
            #[repr(C)]
            pub struct IAppWindow_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                pub Id: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut super::WindowId,
                ) -> windows_core::HRESULT,
            }
        }
        pub mod Xaml {
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct DependencyObject(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                DependencyObject,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            impl windows_core::RuntimeType for DependencyObject {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IDependencyObject>();
            }
            unsafe impl windows_core::Interface for DependencyObject {
                type Vtable = <IDependencyObject as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IDependencyObject as windows_core::Interface>::IID;
            }
            impl core::ops::Deref for DependencyObject {
                type Target = IDependencyObject;
                fn deref(&self) -> &Self::Target {
                    unsafe { core::mem::transmute(self) }
                }
            }
            impl windows_core::RuntimeName for DependencyObject {
                const NAME: &'static str = "Microsoft.UI.Xaml.DependencyObject";
            }
            unsafe impl Send for DependencyObject {}
            unsafe impl Sync for DependencyObject {}
            windows_core::imp::define_interface!(
                IDependencyObject,
                IDependencyObject_Vtbl,
                0xe7beaee7_160e_50f7_8789_d63463f979fa
            );
            impl windows_core::RuntimeType for IDependencyObject {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            #[repr(C)]
            pub struct IDependencyObject_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
            }
            windows_core::imp::define_interface!(
                IUIElement,
                IUIElement_Vtbl,
                0xc3c01020_320c_5cf6_9d24_d396bbfa4d8b
            );
            impl windows_core::RuntimeType for IUIElement {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            impl IUIElement {
                pub(crate) fn XamlRoot(&self) -> windows_core::Result<XamlRoot> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).XamlRoot)(
                            windows_core::Interface::as_raw(self),
                            &mut result__,
                        )
                        .and_then(|| windows_core::imp::Type::from_abi(result__))
                    }
                }
                pub(crate) fn SetXamlRoot<P0>(&self, value: P0) -> windows_core::Result<()>
                where
                    P0: windows_core::Param<XamlRoot>,
                {
                    unsafe {
                        (windows_core::Interface::vtable(self).SetXamlRoot)(
                            windows_core::Interface::as_raw(self),
                            value.param().abi(),
                        )
                        .ok()
                    }
                }
            }
            #[repr(C)]
            pub struct IUIElement_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                DesiredSize: usize,
                AllowDrop: usize,
                SetAllowDrop: usize,
                Opacity: usize,
                SetOpacity: usize,
                Clip: usize,
                SetClip: usize,
                RenderTransform: usize,
                SetRenderTransform: usize,
                Projection: usize,
                SetProjection: usize,
                Transform3D: usize,
                SetTransform3D: usize,
                RenderTransformOrigin: usize,
                SetRenderTransformOrigin: usize,
                IsHitTestVisible: usize,
                SetIsHitTestVisible: usize,
                Visibility: usize,
                SetVisibility: usize,
                RenderSize: usize,
                UseLayoutRounding: usize,
                SetUseLayoutRounding: usize,
                Transitions: usize,
                SetTransitions: usize,
                CacheMode: usize,
                SetCacheMode: usize,
                IsTapEnabled: usize,
                SetIsTapEnabled: usize,
                IsDoubleTapEnabled: usize,
                SetIsDoubleTapEnabled: usize,
                CanDrag: usize,
                SetCanDrag: usize,
                IsRightTapEnabled: usize,
                SetIsRightTapEnabled: usize,
                IsHoldingEnabled: usize,
                SetIsHoldingEnabled: usize,
                ManipulationMode: usize,
                SetManipulationMode: usize,
                PointerCaptures: usize,
                ContextFlyout: usize,
                SetContextFlyout: usize,
                CompositeMode: usize,
                SetCompositeMode: usize,
                Lights: usize,
                CanBeScrollAnchor: usize,
                SetCanBeScrollAnchor: usize,
                ExitDisplayModeOnAccessKeyInvoked: usize,
                SetExitDisplayModeOnAccessKeyInvoked: usize,
                IsAccessKeyScope: usize,
                SetIsAccessKeyScope: usize,
                AccessKeyScopeOwner: usize,
                SetAccessKeyScopeOwner: usize,
                AccessKey: usize,
                SetAccessKey: usize,
                KeyTipPlacementMode: usize,
                SetKeyTipPlacementMode: usize,
                KeyTipHorizontalOffset: usize,
                SetKeyTipHorizontalOffset: usize,
                KeyTipVerticalOffset: usize,
                SetKeyTipVerticalOffset: usize,
                KeyTipTarget: usize,
                SetKeyTipTarget: usize,
                XYFocusKeyboardNavigation: usize,
                SetXYFocusKeyboardNavigation: usize,
                XYFocusUpNavigationStrategy: usize,
                SetXYFocusUpNavigationStrategy: usize,
                XYFocusDownNavigationStrategy: usize,
                SetXYFocusDownNavigationStrategy: usize,
                XYFocusLeftNavigationStrategy: usize,
                SetXYFocusLeftNavigationStrategy: usize,
                XYFocusRightNavigationStrategy: usize,
                SetXYFocusRightNavigationStrategy: usize,
                KeyboardAccelerators: usize,
                KeyboardAcceleratorPlacementTarget: usize,
                SetKeyboardAcceleratorPlacementTarget: usize,
                KeyboardAcceleratorPlacementMode: usize,
                SetKeyboardAcceleratorPlacementMode: usize,
                HighContrastAdjustment: usize,
                SetHighContrastAdjustment: usize,
                TabFocusNavigation: usize,
                SetTabFocusNavigation: usize,
                OpacityTransition: usize,
                SetOpacityTransition: usize,
                Translation: usize,
                SetTranslation: usize,
                TranslationTransition: usize,
                SetTranslationTransition: usize,
                Rotation: usize,
                SetRotation: usize,
                RotationTransition: usize,
                SetRotationTransition: usize,
                Scale: usize,
                SetScale: usize,
                ScaleTransition: usize,
                SetScaleTransition: usize,
                TransformMatrix: usize,
                SetTransformMatrix: usize,
                CenterPoint: usize,
                SetCenterPoint: usize,
                RotationAxis: usize,
                SetRotationAxis: usize,
                ActualOffset: usize,
                ActualSize: usize,
                pub XamlRoot: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut *mut core::ffi::c_void,
                ) -> windows_core::HRESULT,
                pub SetXamlRoot: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut core::ffi::c_void,
                )
                    -> windows_core::HRESULT,
            }
            windows_core::imp::define_interface!(
                IXamlRoot,
                IXamlRoot_Vtbl,
                0x60cb215a_ad15_520a_8b01_4416824f0441
            );
            impl windows_core::RuntimeType for IXamlRoot {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_interface::<Self>();
            }
            impl IXamlRoot {
                pub(crate) fn RasterizationScale(&self) -> windows_core::Result<f64> {
                    unsafe {
                        let mut result__ = core::mem::zeroed();
                        (windows_core::Interface::vtable(self).RasterizationScale)(
                            windows_core::Interface::as_raw(self),
                            &mut result__,
                        )
                        .map(|| result__)
                    }
                }
            }
            #[repr(C)]
            pub struct IXamlRoot_Vtbl {
                pub base__: windows_core::IInspectable_Vtbl,
                Content: usize,
                Size: usize,
                pub RasterizationScale: unsafe extern "system" fn(
                    *mut core::ffi::c_void,
                    *mut f64,
                )
                    -> windows_core::HRESULT,
            }
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct UIElement(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                UIElement,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            windows_core::imp::required_hierarchy!(UIElement, DependencyObject);
            impl windows_core::RuntimeType for UIElement {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IUIElement>();
            }
            unsafe impl windows_core::Interface for UIElement {
                type Vtable = <IUIElement as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IUIElement as windows_core::Interface>::IID;
            }
            impl core::ops::Deref for UIElement {
                type Target = IUIElement;
                fn deref(&self) -> &Self::Target {
                    unsafe { core::mem::transmute(self) }
                }
            }
            impl windows_core::RuntimeName for UIElement {
                const NAME: &'static str = "Microsoft.UI.Xaml.UIElement";
            }
            unsafe impl Send for UIElement {}
            unsafe impl Sync for UIElement {}
            #[repr(transparent)]
            #[derive(Clone, Debug, Eq, PartialEq)]
            pub struct XamlRoot(windows_core::IUnknown);
            windows_core::imp::interface_hierarchy!(
                XamlRoot,
                windows_core::IUnknown,
                windows_core::IInspectable
            );
            impl windows_core::RuntimeType for XamlRoot {
                const SIGNATURE: windows_core::imp::ConstBuffer =
                    windows_core::imp::ConstBuffer::for_class::<Self, IXamlRoot>();
            }
            unsafe impl windows_core::Interface for XamlRoot {
                type Vtable = <IXamlRoot as windows_core::Interface>::Vtable;
                const IID: windows_core::GUID = <IXamlRoot as windows_core::Interface>::IID;
            }
            impl core::ops::Deref for XamlRoot {
                type Target = IXamlRoot;
                fn deref(&self) -> &Self::Target {
                    unsafe { core::mem::transmute(self) }
                }
            }
            impl windows_core::RuntimeName for XamlRoot {
                const NAME: &'static str = "Microsoft.UI.Xaml.XamlRoot";
            }
            unsafe impl Send for XamlRoot {}
            unsafe impl Sync for XamlRoot {}
            pub mod Hosting {
                #[repr(transparent)]
                #[derive(Clone, Debug, Eq, PartialEq)]
                pub struct DesktopWindowXamlSource(windows_core::IUnknown);
                windows_core::imp::interface_hierarchy!(
                    DesktopWindowXamlSource,
                    windows_core::IUnknown,
                    windows_core::IInspectable
                );
                impl DesktopWindowXamlSource {
                    pub(crate) fn new() -> windows_core::Result<Self> {
                        Self::IDesktopWindowXamlSourceFactory(|this| unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(this).CreateInstance)(
                                windows_core::Interface::as_raw(this),
                                core::ptr::null_mut(),
                                core::ptr::null_mut(),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        })
                    }
                    fn IDesktopWindowXamlSourceFactory<
                        R,
                        F: FnOnce(&IDesktopWindowXamlSourceFactory) -> windows_core::Result<R>,
                    >(
                        callback: F,
                    ) -> windows_core::Result<R> {
                        static SHARED: windows_core::imp::FactoryCache<
                            DesktopWindowXamlSource,
                            IDesktopWindowXamlSourceFactory,
                        > = windows_core::imp::FactoryCache::new();
                        SHARED.call(callback)
                    }
                }
                impl windows_core::RuntimeType for DesktopWindowXamlSource {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_class::<Self, IDesktopWindowXamlSource>(
                        );
                }
                unsafe impl windows_core::Interface for DesktopWindowXamlSource {
                    type Vtable = <IDesktopWindowXamlSource as windows_core::Interface>::Vtable;
                    const IID: windows_core::GUID =
                        <IDesktopWindowXamlSource as windows_core::Interface>::IID;
                }
                impl core::ops::Deref for DesktopWindowXamlSource {
                    type Target = IDesktopWindowXamlSource;
                    fn deref(&self) -> &Self::Target {
                        unsafe { core::mem::transmute(self) }
                    }
                }
                impl windows_core::RuntimeName for DesktopWindowXamlSource {
                    const NAME: &'static str = "Microsoft.UI.Xaml.Hosting.DesktopWindowXamlSource";
                }
                unsafe impl Send for DesktopWindowXamlSource {}
                unsafe impl Sync for DesktopWindowXamlSource {}
                windows_core::imp::define_interface!(
                    IDesktopWindowXamlSource,
                    IDesktopWindowXamlSource_Vtbl,
                    0x553af92c_1381_51d6_bee0_f34beb042ea8
                );
                impl windows_core::RuntimeType for IDesktopWindowXamlSource {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                }
                impl IDesktopWindowXamlSource {
                    pub(crate) fn Content(&self) -> windows_core::Result<super::UIElement> {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).Content)(
                                windows_core::Interface::as_raw(self),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub(crate) fn SetContent<P0>(&self, value: P0) -> windows_core::Result<()>
                    where
                        P0: windows_core::Param<super::UIElement>,
                    {
                        unsafe {
                            (windows_core::Interface::vtable(self).SetContent)(
                                windows_core::Interface::as_raw(self),
                                value.param().abi(),
                            )
                            .ok()
                        }
                    }
                    pub(crate) fn SiteBridge(
                        &self,
                    ) -> windows_core::Result<super::super::Content::DesktopChildSiteBridge>
                    {
                        unsafe {
                            let mut result__ = core::mem::zeroed();
                            (windows_core::Interface::vtable(self).SiteBridge)(
                                windows_core::Interface::as_raw(self),
                                &mut result__,
                            )
                            .and_then(|| windows_core::imp::Type::from_abi(result__))
                        }
                    }
                    pub(crate) fn Initialize(
                        &self,
                        parentwindowid: super::super::WindowId,
                    ) -> windows_core::Result<()> {
                        unsafe {
                            (windows_core::Interface::vtable(self).Initialize)(
                                windows_core::Interface::as_raw(self),
                                parentwindowid,
                            )
                            .ok()
                        }
                    }
                }
                #[repr(C)]
                pub struct IDesktopWindowXamlSource_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub Content: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                    pub SetContent: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                    HasFocus: usize,
                    SystemBackdrop: usize,
                    SetSystemBackdrop: usize,
                    pub SiteBridge: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                    TakeFocusRequested: usize,
                    RemoveTakeFocusRequested: usize,
                    GotFocus: usize,
                    RemoveGotFocus: usize,
                    NavigateFocus: usize,
                    pub Initialize: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        super::super::WindowId,
                    )
                        -> windows_core::HRESULT,
                }
                windows_core::imp::define_interface!(
                    IDesktopWindowXamlSourceFactory,
                    IDesktopWindowXamlSourceFactory_Vtbl,
                    0x7d2db617_14e7_5d49_aeec_ae10887e595d
                );
                impl windows_core::RuntimeType for IDesktopWindowXamlSourceFactory {
                    const SIGNATURE: windows_core::imp::ConstBuffer =
                        windows_core::imp::ConstBuffer::for_interface::<Self>();
                }
                #[repr(C)]
                pub struct IDesktopWindowXamlSourceFactory_Vtbl {
                    pub base__: windows_core::IInspectable_Vtbl,
                    pub CreateInstance: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                        *mut *mut core::ffi::c_void,
                    )
                        -> windows_core::HRESULT,
                }
            }
        }
    }
}
pub mod Windows {
    pub mod Graphics {
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub struct RectInt32 {
            pub x: i32,
            pub y: i32,
            pub width: i32,
            pub height: i32,
        }
        impl windows_core::imp::TypeKind for RectInt32 {
            type TypeKind = windows_core::imp::CopyType;
        }
        impl windows_core::RuntimeType for RectInt32 {
            const SIGNATURE: windows_core::imp::ConstBuffer =
                windows_core::imp::ConstBuffer::from_slice(
                    b"struct(Windows.Graphics.RectInt32;i4;i4;i4;i4)",
                );
        }
    }
}
