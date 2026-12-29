# Snowboard flight logic: no Zephyr includes (RFC 0002 §2.3), except in shim/.
zephyr_library_named(fc)

zephyr_library_sources(src/crsf.c)

# Modules with two implementations of the same API. rust.cmake adds the generated
# headers to the include path, ahead of the hand-written ones added below.
if(CONFIG_FC_RUST)
  zephyr_library_sources(shim/fc_shim.c)
  include(rust.cmake)
else()
  zephyr_library_sources(
    src/arming.c
    src/axis_stats.c
  )
endif()

# Public headers: callers use #include <fc/arming.h>
zephyr_include_directories(include)
