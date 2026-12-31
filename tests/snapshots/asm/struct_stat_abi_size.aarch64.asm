
struct_stat_abi_size.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0xc0]!
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	add	x0, sp, #0x18
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	w16, [x1, #0x10]
               	str	w16, [x0, #0x10]
               	ldrb	w16, [x1, #0x14]
               	strb	w16, [x0, #0x14]
               	bl	<addr>
               	mov	x20, x0
               	tbz	w20, #0x1f, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	cmp	x0, #0x10
               	b.eq	<addr>
               	add	x0, sp, #0x18
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	stp	xzr, xzr, [sp, #0x30]
               	stp	xzr, xzr, [sp, #0x40]
               	stp	xzr, xzr, [sp, #0x50]
               	stp	xzr, xzr, [sp, #0x60]
               	stp	xzr, xzr, [sp, #0x70]
               	stp	xzr, xzr, [sp, #0x80]
               	stp	xzr, xzr, [sp, #0x90]
               	stp	xzr, xzr, [sp, #0xa0]
               	mov	x0, x20
               	add	x1, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	add	x0, sp, #0x18
               	bl	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	ldr	x0, [sp, #0x60]
               	cmp	x0, #0x10
               	b.eq	<addr>
               	add	x0, sp, #0x18
               	bl	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	ldr	w0, [sp, #0x40]
               	and	x0, x0, #0xf000
               	cmp	w0, #0x8, lsl #12       // =0x8000
               	b.eq	<addr>
               	add	x0, sp, #0x18
               	bl	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, x20
               	bl	<addr>
               	add	x0, sp, #0x18
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
