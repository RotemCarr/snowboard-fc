# Builds the crate in rust/ with cargo, as part of the Zephyr build:
#   - its build.rs generates fc/<module>.h with cbindgen
#   - the static library is linked into the image
find_program(CARGO cargo REQUIRED HINTS $ENV{HOME}/.cargo/bin)

# The Rust target must use the same float ABI as the C code.
if(CONFIG_CPU_CORTEX_M33 AND CONFIG_FPU AND CONFIG_FP_HARDABI)
  set(RUST_TARGET thumbv8m.main-none-eabihf)
elseif(CONFIG_CPU_CORTEX_M33)
  set(RUST_TARGET thumbv8m.main-none-eabi)
elseif(CONFIG_ARCH_POSIX AND CONFIG_64BIT) # native_sim/native/64
  set(RUST_TARGET ${CMAKE_HOST_SYSTEM_PROCESSOR}-unknown-linux-gnu)
else()
  message(FATAL_ERROR "lib/fc: no Rust target mapped for this CPU")
endif()

set(RUST_DIR ${CMAKE_CURRENT_LIST_DIR}/rust)
set(RUST_OUT ${CMAKE_CURRENT_BINARY_DIR}/rust)
set(RUST_INC ${CMAKE_CURRENT_BINARY_DIR}/include)
set(RUST_LIB ${RUST_OUT}/${RUST_TARGET}/release/libfc_rust.a)

# Always invoke cargo: it tracks its own dependencies and is a no-op when fresh.
add_custom_target(fc_rust_build
  COMMAND ${CMAKE_COMMAND} -E env HEADER_OUT_DIR=${RUST_INC}
          ${CARGO} build --release --locked
          --target ${RUST_TARGET}
          --target-dir ${RUST_OUT}
  WORKING_DIRECTORY ${RUST_DIR} # so that rustup sees rust-toolchain.toml
  BYPRODUCTS ${RUST_LIB} ${RUST_INC}/fc/arming.h ${RUST_INC}/fc/axis_stats.h
  COMMENT "cargo build fc_rust (${RUST_TARGET})"
  VERBATIM
)

add_library(fc_rust STATIC IMPORTED GLOBAL)
set_target_properties(fc_rust PROPERTIES IMPORTED_LOCATION ${RUST_LIB})
add_dependencies(fc_rust fc_rust_build)
# The C libraries go first. Otherwise the Rust library's own memcpy, memset and
# soft-float routines would replace them in the whole image.
zephyr_link_libraries(
  $<TARGET_PROPERTY:linker,c_library>
  $<TARGET_PROPERTY:linker,rt_library>
  fc_rust
)

# Every C file may include the generated headers, so cargo has to run first.
add_dependencies(zephyr_generated_headers fc_rust_build)
zephyr_include_directories(${RUST_INC})
