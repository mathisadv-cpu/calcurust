#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod convert;
mod engine;
mod paint;
mod programmer;
mod real;
mod theme;
mod update;
mod window;

fn main() -> Result<(), winit::error::EventLoopError> {
    window::run()
}
