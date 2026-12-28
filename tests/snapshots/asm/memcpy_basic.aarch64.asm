
memcpy_basic.aarch64:	file format elf64-littleaarch64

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

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	mov	x20, x0
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	mov	x1, #0x4141             // =16705
               	movk	x1, #0x4141, lsl #16
               	str	w1, [x20]
               	ldr	w16, [x20]
               	str	w16, [x0]
               	ldrb	w0, [x0]
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
