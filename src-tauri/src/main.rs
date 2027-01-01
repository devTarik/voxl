// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::process::ExitCode;

use voice_to_text_lib::{
    CMD_CANCEL, CMD_START, CMD_STATUS, CMD_STOP, CMD_TOGGLE, send_cli_command,
};

fn main() -> ExitCode {
    if let Some(arg) = env::args().nth(1) {
        let cmd = match arg.as_str() {
            "--toggle" => Some(CMD_TOGGLE),
            "--start" => Some(CMD_START),
            "--stop" => Some(CMD_STOP),
            "--cancel" => Some(CMD_CANCEL),
            "--status" => Some(CMD_STATUS),
            "--help" | "-h" => {
                println!(
                    "VoxL — offline-first voice typing assistant\n\n\
                     Usage:\n  \
                     voxl              Start the VoxL tray application\n  \
                     voxl --toggle     Start/stop recording\n  \
                     voxl --start      Start recording\n  \
                     voxl --stop       Stop recording and transcribe\n  \
                     voxl --cancel     Cancel active recording\n  \
                     voxl --status     Show current status"
                );
                return ExitCode::SUCCESS;
            }
            _ => None,
        };

        if let Some(cmd) = cmd {
            return match send_cli_command(cmd) {
                Ok(reply) => {
                    println!("{reply}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            };
        }
    }

    voice_to_text_lib::run();
    ExitCode::SUCCESS
}
