/* The few things Rust needs from the C side. */
#include <errno.h>
#include <stddef.h>
#include <zephyr/kernel.h>
#include <zephyr/sys/printk.h>
#include <fc/arming.h>
#include <fc/axis_stats.h>

/* errno values differ between C libraries, so Rust reads them from here. */
const int fc_rust_einval = EINVAL;
const int fc_rust_eoverflow = EOVERFLOW;

#ifndef FC_RUST_GENERATED
#error "CONFIG_FC_RUST=y must use the generated headers, not the ones in lib/fc/include"
#endif

/* A Rust panic becomes a Zephyr fatal error. */
FUNC_NORETURN void fc_rust_panic(const char *file, size_t file_len, uint32_t line)
{
	printk("Rust panic at %.*s:%u\n", (int)file_len, file, line);
	k_panic();
	CODE_UNREACHABLE;
}
