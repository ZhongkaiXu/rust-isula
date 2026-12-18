use std::env;
use std::process;

use risula::cli::{self, Action};
use risula::{
    client::{Client, InfoResponse, Protocol, REST_UNSUPPORTED},
    commands::{containers, images, networks, volumes},
};

// The CLI waits for RPCs; it does not need one worker thread per CPU.
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let env_host = env::var("ISULAD_HOST").ok();
    let env_protocol =
        env::var_os("RISULA_PROTOCOL").map(|value| value.to_string_lossy().into_owned());

    match cli::parse_with_env(&args, env_host.as_deref(), env_protocol.as_deref()) {
        Ok(Action::Help(topic)) => cli::print_help(topic),
        Ok(Action::Version) => println!("Version {}", env!("CARGO_PKG_VERSION")),
        Ok(Action::Invoke(command)) if command.name == "version" => {
            match Client::new(&command.host, command.protocol).version().await {
                Ok(server) => {
                    println!("Client:\n  Version:\t{}", env!("CARGO_PKG_VERSION"));
                    println!("\nServer:\n  Version:\t{}", server.version);
                    println!("  Git commit:\t{}", server.git_commit);
                    println!("  Built:\t{}", server.build_time);
                }
                Err(error) => {
                    eprintln!("risula version: {error}");
                    process::exit(1);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "info" => {
            match Client::new(&command.host, command.protocol).info().await {
                Ok(info) => print_info(&info),
                Err(error) => {
                    eprintln!("risula info: {error}");
                    process::exit(1);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "ps" => {
            if let Err(error) = containers::ps::run(&command).await {
                eprintln!("risula ps: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "inspect" => {
            if let Err(error) = containers::inspect::run(&command).await {
                eprintln!("risula inspect: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "stats" => {
            if let Err(error) = containers::stats::run(&command).await {
                eprintln!("risula stats: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "port" => {
            if let Err(error) = containers::port::run(&command).await {
                eprintln!("risula port: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        // Commands below still call gRPC directly. Never silently switch transports.
        Ok(Action::Invoke(command)) if command.protocol == Protocol::Rest => {
            eprintln!("risula {}: {REST_UNSUPPORTED}", command.name);
            process::exit(1);
        }
        Ok(Action::Invoke(command)) if command.name == "volume rm" => {
            if !volumes::remove::run(&command).await {
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "volume prune" => {
            if let Err(error) = volumes::prune::run(&command).await {
                eprintln!("risula volume prune: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "network rm" => {
            if let Err(error) = networks::remove::run(&command).await {
                eprintln!("risula network rm: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "network inspect" => {
            if let Err(error) = networks::inspect::run(&command).await {
                eprintln!("risula network inspect: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "network create" => {
            if let Err(error) = networks::create::run(&command).await {
                eprintln!("risula network create: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "network ls" => {
            if let Err(error) = networks::list::run(&command).await {
                eprintln!("risula network ls: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "volume ls" => {
            if let Err(error) = volumes::list::run(&command).await {
                eprintln!("risula volume ls: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "update" => {
            if let Err(error) = containers::update::run(&command).await {
                eprintln!("risula update: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "export" => {
            if let Err(error) = containers::export::run(&command).await {
                eprintln!("risula export: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "events" => {
            if let Err(error) = containers::events::run(&command).await {
                eprintln!("risula events: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "logs" => {
            if let Err(error) = containers::logs::run(&command).await {
                eprintln!("risula logs: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "cp" => {
            if let Err(error) = containers::cp::run(&command).await {
                eprintln!("risula cp: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "attach" => {
            match containers::attach::run(&command).await {
                Ok(code) => process::exit(code),
                Err(error) => {
                    eprintln!("risula attach: {}", error.message);
                    process::exit(error.exit_code);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "exec" => {
            match containers::exec::run(&command).await {
                Ok(code) => process::exit(code),
                Err(error) => {
                    eprintln!("risula exec: {}", error.message);
                    process::exit(error.exit_code);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "top" => {
            if let Err(error) = containers::top::run(&command).await {
                eprintln!("risula top: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "wait" => {
            if !containers::wait::run(&command).await {
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "images" => {
            if let Err(error) = images::list::run(&command).await {
                eprintln!("risula images: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "import" => {
            if let Err(error) = images::import::run(&command).await {
                eprintln!("risula import: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "login" => {
            if let Err(error) = images::login::run(&command).await {
                eprintln!("risula login: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "logout" => {
            if let Err(error) = images::logout::run(&command).await {
                eprintln!("risula logout: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "load" => {
            if let Err(error) = images::load::run(&command).await {
                eprintln!("risula load: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "pull" => {
            if let Err(error) = images::pull::run(&command).await {
                eprintln!("risula pull: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "search" => {
            if let Err(error) = images::search::run(&command).await {
                eprintln!("risula search: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "tag" => {
            if let Err(error) = images::tag::run(&command).await {
                eprintln!("risula tag: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "rmi" => {
            if !images::rmi::run(&command).await {
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "create" => {
            if let Err(error) = containers::create::run(&command).await {
                eprintln!("risula create: {}", error.message);
                process::exit(error.exit_code);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "run" => {
            match containers::run::run(&command).await {
                Ok(code) => process::exit(code),
                Err(error) => {
                    eprintln!("risula run: {}", error.message);
                    process::exit(error.exit_code);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "start" => {
            process::exit(containers::start::run(&command).await);
        }
        Ok(Action::Invoke(command)) if command.name == "restart" => {
            match containers::restart::run(&command).await {
                Ok(true) => {}
                Ok(false) => process::exit(1),
                Err(error) => {
                    eprintln!("risula restart: {error}");
                    process::exit(125);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "rename" => {
            if let Err(error) = containers::rename::run(&command).await {
                eprintln!("risula rename: {error}");
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "unpause" => {
            if !containers::unpause::run(&command).await {
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "pause" => {
            if !containers::pause::run(&command).await {
                process::exit(1);
            }
        }
        Ok(Action::Invoke(command)) if command.name == "kill" => {
            match containers::kill::run(&command).await {
                Ok(true) => {}
                Ok(false) => process::exit(1),
                Err(error) => {
                    eprintln!("risula kill: {}", error.message);
                    process::exit(error.exit_code);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "rm" => {
            match containers::rm::run(&command).await {
                Ok(true) => {}
                Ok(false) => process::exit(1),
                Err(error) => {
                    eprintln!("risula rm: {error}");
                    process::exit(125);
                }
            }
        }
        Ok(Action::Invoke(command)) if command.name == "stop" => {
            match containers::stop::run(&command).await {
                Ok(true) => {}
                Ok(false) => process::exit(1),
                Err(error) => {
                    eprintln!("risula stop: {error}");
                    process::exit(125);
                }
            }
        }
        Ok(Action::Invoke(command)) => {
            eprintln!("risula {}: command is not implemented", command.name);
            process::exit(1);
        }
        Err(error) => {
            eprintln!("risula: {}", error.message);
            process::exit(error.exit_code);
        }
    }
}

fn print_if_present(label: &str, value: &str) {
    if !value.is_empty() {
        println!("{label}: {value}");
    }
}

fn print_info(info: &InfoResponse) {
    println!("Containers: {}", info.containers_num);
    println!(" Running: {}", info.c_running);
    println!(" Paused: {}", info.c_paused);
    println!(" Stopped: {}", info.c_stopped);
    println!("Images: {}", info.images_num);
    print_if_present("Server Version", &info.version);
    print_if_present("Storage Driver", &info.driver_name);
    for line in info.driver_status.lines() {
        println!(" {line}");
    }
    print_if_present("Logging Driver", &info.logging_driver);
    print_if_present("Cgroup Driver", &info.cgroup_driver);
    print_if_present("Hugetlb Pagesize", &info.huge_page_size);
    print_if_present("Kernel Version", &info.kversion);
    print_if_present("Operating System", &info.operating_system);
    print_if_present("OSType", &info.os_type);
    print_if_present("Architecture", &info.architecture);
    println!("CPUs: {}", info.cpus);
    println!("Total Memory: {} GB", info.total_mem);
    print_if_present("Name", &info.nodename);
    print_if_present("iSulad Root Dir", &info.isulad_root_dir);
    print_if_present("Http Proxy", &info.http_proxy);
    print_if_present("Https Proxy", &info.https_proxy);
    print_if_present("No Proxy", &info.no_proxy);
}
