fn main() {
 let output=std::env::args().nth(1).expect("output path");
 windows_bindgen::builder().input_default().minimal().dead_code().flat().output(output)
 .filters(["Windows.System.DispatcherQueue::{GetForCurrentThread,TryEnqueue,ShutdownStarting,ShutdownCompleted}", "Windows.System.DispatcherQueueController::{DispatcherQueue,ShutdownQueueAsync}"]).write();
}