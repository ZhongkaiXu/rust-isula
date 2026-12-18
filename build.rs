use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    std::env::set_var("PROTOC", protoc);
    let protos = [
        PathBuf::from("proto/container.proto"),
        PathBuf::from("proto/images.proto"),
        PathBuf::from("proto/volumes.proto"),
        PathBuf::from("proto/network.proto"),
    ];
    let includes = [PathBuf::from("proto"), protoc_bin_vendored::include_path()?];
    // Reuse the CLI's response types for REST. iSulad omits default values
    // and uses camel case for just the three container state counters.
    let mut builder = tonic_prost_build::configure();
    for message in [".containers.VersionResponse", ".containers.InfoResponse"] {
        builder =
            builder.message_attribute(message, "#[derive(serde::Deserialize)] #[serde(default)]");
    }
    for (field, key) in [
        ("c_running", "cRunning"),
        ("c_paused", "cPaused"),
        ("c_stopped", "cStopped"),
    ] {
        builder = builder.field_attribute(
            format!(".containers.InfoResponse.{field}"),
            format!("#[serde(alias = \"{key}\")]"),
        );
    }
    builder.compile_protos(&protos, &includes)?;
    Ok(())
}
