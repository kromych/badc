
sroa_runtime_index_stays_memory.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<pick>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x2, sp
               	ldr	x3, [x0]
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, #0x1
               	str	x3, [sp]
               	ldr	x3, [x0, #0x8]
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x8]
               	ldr	x3, [x0, #0x10]
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x10]
               	ldr	x3, [x0, #0x18]
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x18]
               	ldr	x3, [x0, #0x20]
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x20]
               	ldr	x3, [x0, #0x28]
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x28]
               	ldr	x3, [x0, #0x30]
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, #0x1
               	str	x3, [sp, #0x30]
               	ldr	x0, [x0, #0x38]
               	add	x0, x0, x0, lsl #1
               	add	x0, x0, #0x1
               	str	x0, [sp, #0x38]
               	and	x0, x1, #0x7
               	ldr	x0, [x2, x0, lsl #3]
               	add	x1, x1, #0x5
               	and	x1, x1, #0x7
               	ldr	x1, [x2, x1, lsl #3]
               	add	x0, x0, x1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
