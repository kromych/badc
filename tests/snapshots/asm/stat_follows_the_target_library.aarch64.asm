
stat_follows_the_target_library.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x1c0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x1b0]
               	add	x29, sp, #0x1b0
               	mov	x21, x1
               	cmp	w0, #0x1
               	b.le	<addr>
               	ldr	x0, [x21, #0x8]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	cbnz	x20, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x1b0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x1c0
               	ret
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	mov	x22, x0
               	mov	x0, x20
               	bl	<addr>
               	add	x1, sp, #0x30
               	bl	<addr>
               	str	x0, [sp, #0x28]
               	ldr	x0, [x21, #0x8]
               	add	x1, sp, #0xb0
               	bl	<addr>
               	ldr	x1, [sp, #0x30]
               	ldr	x2, [sp, #0xb0]
               	cmp	x1, x2
               	cset	x2, eq
               	ldr	x1, [sp, #0x38]
               	ldr	x3, [sp, #0xb8]
               	cmp	x1, x3
               	cset	x3, eq
               	ldr	x1, [sp, #0x60]
               	cmp	x1, x22
               	mov	x5, #0x0                // =0
               	b.ne	<addr>
               	ldr	x1, [sp, #0xe0]
               	cmp	x1, x22
               	cset	x5, eq
               	ldr	w1, [sp, #0x40]
               	ldr	w4, [sp, #0xc0]
               	cmp	w1, w4
               	cset	x6, eq
               	and	x1, x1, #0xf000
               	mov	x17, #0x8000            // =32768
               	cmp	w1, w17
               	cset	x7, eq
               	mov	x4, x3
               	mov	x3, x2
               	mov	x2, x0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [sp, #0x28]
               	bl	<addr>
               	bl	<addr>
               	str	wzr, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x130
               	bl	<addr>
               	mov	x21, x0
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x2
               	cset	x2, eq
               	mov	x1, x21
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x130
               	bl	<addr>
               	mov	x1, x0
               	ldr	w0, [sp, #0x140]
               	and	x0, x0, #0xf000
               	mov	x17, #0x4000            // =16384
               	cmp	w0, w17
               	cset	x2, eq
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x1b0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x1c0
               	ret
