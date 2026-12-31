
read_modify_write_loop_returns_the_value_read.aarch64:	file format elf64-littleaarch64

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

<bump_until>:
               	mov	x4, x0
               	ldr	x0, [x4]
               	add	x2, x0, #0x1
               	cmp	x0, x1
               	b.ge	<addr>
               	mov	x0, x2
               	add	x2, x0, #0x1
               	cmp	x0, x1
               	b.lt	<addr>
               	str	x2, [x4]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	xzr, [sp, #0x8]
               	add	x0, sp, #0x8
               	mov	x1, #0x9                // =9
               	bl	<addr>
               	cmp	x0, #0x9
               	mov	x0, #0x0                // =0
               	b.ne	<addr>
               	ldr	x0, [sp, #0x8]
               	cmp	x0, #0xa
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
