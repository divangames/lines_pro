# Windows tray repaint fix

Upstream eframe 0.31.1 (MIT OR Apache-2.0), retained licenses alongside this file.
In src/native/run.rs scheduled frames for hidden Windows windows run directly: Windows does not send WM_PAINT after request_redraw for these windows. This avoids stalled tray commands and ControlFlow::Poll spinning. Visible windows keep the original repaint path.
