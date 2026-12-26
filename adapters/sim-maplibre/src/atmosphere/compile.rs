//! Compiles pipelines that the driver may refuse without taking the whole view down.

/// Runs `build` and returns what it made, or what the graphics driver has against it.
///
/// Without this an error reaches the device's own handler, which ends the renderer.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn checked<T>(device: &wgpu::Device, build: impl FnOnce() -> T) -> Result<T, String> {
    use std::task::{Context, Poll, Waker};

    // A shader that the driver's compiler refuses is an internal error, not a validation one.
    let filters = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal];
    let [validation, internal] = filters.map(|filter| device.push_error_scope(filter));
    let built = build();
    // Scopes end in the reverse order. A native device answers at once.
    for scope in [internal, validation] {
        let answer = std::pin::pin!(scope.pop()).poll(&mut Context::from_waker(Waker::noop()));
        if let Poll::Ready(Some(error)) = answer {
            return Err(error.to_string());
        }
    }
    Ok(built)
}

/// Runs `build`. A browser answers only later, so there its device reports the error.
#[cfg(target_arch = "wasm32")]
pub(super) fn checked<T>(_device: &wgpu::Device, build: impl FnOnce() -> T) -> Result<T, String> {
    Ok(build())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
