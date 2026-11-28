fn main() {
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../docs/logo/deplyd.ico");
        resource
            .compile()
            .expect("the icon should embed into deplyd.exe");
    }
}
