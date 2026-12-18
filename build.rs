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
    // iSulad's simplified REST JSON omits default values and uses a few
    // different field names. Keep the CLI's response types shared.
    let mut builder = tonic_prost_build::configure();
    for message in [
        "VersionResponse",
        "InfoResponse",
        "ListResponse",
        "Container",
        "StatsResponse",
        "Container_info",
    ] {
        builder = builder.message_attribute(
            format!(".containers.{message}"),
            "#[derive(serde::Deserialize)] #[serde(default)]",
        );
    }
    for (field, key) in [
        ("InfoResponse.c_running", "cRunning"),
        ("InfoResponse.c_paused", "cPaused"),
        ("InfoResponse.c_stopped", "cStopped"),
        ("Container.created", "Created"),
        ("Container.health_state", "HealthState"),
        ("StatsResponse.containers", "container_stats"),
    ] {
        builder = builder.field_attribute(
            format!(".containers.{field}"),
            format!("#[serde(alias = \"{key}\")]"),
        );
    }
    builder.compile_protos(&protos, &includes)?;
    Ok(())
}
