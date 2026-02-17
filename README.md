# RunixOS UI Framework

A high-performance, modern UI framework built from the ground up in Rust, leveraging cutting-edge rendering and layout technologies.

## 🏗 Architecture

The framework is divided into several specialized crates to maintain a clean separation of concerns and enable modular development:

- **`runix-core`**: The foundational widget tree, state management, and trait definitions.
- **`runix-layout`**: A bridge to the **Taffy** layout engine, handling complex flexbox and grid calculations.
- **`runix-render`**: The rendering abstraction layer using **Vello** (WGPU-based 2D vector graphics) for high-performance, resolution-independent UI.
- **`runix-events`**: An intelligent event propagation and hit-testing system with support for hover, click, scroll, and drag interactions.
- **`runix-hmr`**: A specialized utility crate that provides a **Stable Rust HMR** (Hot Module Reload) interface using traits and macros.

## ✨ Key Features

### 1. High-Performance Vector Rendering
By utilizing **Vello**, the framework offloads complex path and gradient rendering to the GPU. This ensures smooth animations and crisp text at any zoom level without the overhead of traditional CPU-bound rasterization.

### 2. Advanced Layout System
Deep integration with **Taffy** allows for modern web-like layout capabilities (Flexbox) while maintaining the performance of native code. It supports absolute positioning, margins, padding, and complex nesting.

### 3. UI Virtualization
Implemented a robust `VirtualList` system capable of handling thousands of elements (e.g., in the File Manager example) with constant memory and CPU usage by only laying out and rendering visible nodes.

### 4. Optimized Build System
A custom `rustc-wrapper.sh` implements a hybrid linking strategy:
- **Development**: Uses **Dynamic Linking** (`dylib`) for internal crates, significantly reducing link times for iterative development.
- **Production**: Automatically switches to **Static Linking** with **LTO** and **Panic Abort** strategy, producing a single, highly optimized, and self-contained binary.

### 5. Stable Hot Module Reload (HMR)
Unlike many HMR implementations that require raw pointers or unsafe C-ABI signatures, Runix provides a macro-based system (`hmr_export!`) that allows reloading standard Rust code (using `String`, `Vec`, etc.) without restarting the application.

## 🚀 Examples

The repository contains several demonstration examples:
- `counter`: A simple reactive counter showing state-driven UI updates.
- `file_manager`: A complex application featuring sidebar navigation, scrollable lists, and UI virtualization for browsing large directories.
- `dock`: A specialized Wayland Layer Shell example demonstrating background windowing and transparency.
- `rotating_triangle`: Demonstrates GPU-accelerated animation.
- `hmr`: A live demonstration of stable hot module reloading.

## 🛠 Getting Started

### Prerequisites
- Rust 1.83+
- Linux x86_64 / ARM64 (for `wild` linker)
- Wayland (for `dock` example) or X11.

### Running Examples
```bash
# Standard run
cargo run -p counter

# High-performance release build
cargo run --release -p file_manager
```

### Trying HMR
```bash
# Start the HMR host
cargo run -p hmr --features dynamic

# In another terminal, edit `examples/hmr_logic/src/lib.rs`
# Watch the host update the UI instantly without restarting!
```