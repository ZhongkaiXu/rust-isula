use std::io::ErrorKind;
use std::os::unix::net::UnixListener;
use std::process::Command;

use risula::cli::{self, Action, Invocation, DEFAULT_HOST};
use risula::client::Protocol;

fn invocation(args: &[&str], protocol: Option<&str>) -> Invocation {
    let args = args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
    let Action::Invoke(command) = cli::parse_with_env(&args, None, protocol).unwrap() else {
        panic!("expected a daemon command");
    };
    command
}

#[test]
fn defaults_to_grpc_and_preserves_the_default_socket() {
    for value in [None, Some(""), Some("grpc")] {
        let command = invocation(&["version"], value);
        assert_eq!(command.protocol, Protocol::Grpc);
        assert_eq!(command.host, DEFAULT_HOST);
    }
}

#[test]
fn protocol_and_host_are_independent_of_command_options() {
    let command = invocation(
        &["ps", "-q", "--protocol=rest", "-H", "unix:///tmp/test.sock"],
        Some("grpc"),
    );
    assert_eq!(command.protocol, Protocol::Rest);
    assert_eq!(command.host, "unix:///tmp/test.sock");
    assert_eq!(command.options.len(), 1);
    assert_eq!(command.options[0].name, "quiet");
}

#[test]
fn explicit_protocol_overrides_even_an_invalid_environment_value() {
    let command = invocation(&["network", "ls", "--protocol", "grpc"], Some("invalid"));
    assert_eq!(command.protocol, Protocol::Grpc);
    let command = invocation(&["volume", "ls"], Some("rest"));
    assert_eq!(command.protocol, Protocol::Rest);
}

#[test]
fn protocol_after_a_positional_or_separator_is_a_container_argument() {
    for args in [
        &["run", "busybox", "--protocol", "rest"][..],
        &["run", "--", "busybox", "--protocol", "rest"][..],
    ] {
        let command = invocation(args, None);
        assert_eq!(command.protocol, Protocol::Grpc);
        assert_eq!(command.args, ["busybox", "--protocol", "rest"]);
    }
}

#[test]
fn invalid_or_missing_protocol_is_an_option_error() {
    for args in [
        &["version", "--protocol"][..],
        &["version", "--protocol="][..],
        &["version", "--protocol", "auto"][..],
        &["version"][..],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_risula"))
            .env("RISULA_PROTOCOL", "invalid")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(125));
        assert!(String::from_utf8_lossy(&output.stderr).contains("protocol"));
    }
}

#[test]
fn help_and_local_version_do_not_need_a_valid_protocol() {
    for args in [&["--help"][..], &["info", "--help"][..], &["--version"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_risula"))
            .env("RISULA_PROTOCOL", "invalid")
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        if args.contains(&"--help") {
            assert!(String::from_utf8_lossy(&output.stdout).contains("--protocol"));
        }
    }
}

#[test]
fn unsupported_rest_commands_never_contact_the_daemon() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("isulad.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    for (protocol, args) in [
        ("grpc", &["version", "--protocol", "rest"][..]),
        ("rest", &["info"][..]),
        ("rest", &["rm", "example"][..]),
        ("grpc", &["network", "ls", "--protocol=rest"][..]),
        ("grpc", &["volume", "prune", "--protocol", "rest"][..]),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_risula"))
            .env("ISULAD_HOST", format!("unix://{}", socket.display()))
            .env("RISULA_PROTOCOL", protocol)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("REST is not supported"));
        assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    }
}
