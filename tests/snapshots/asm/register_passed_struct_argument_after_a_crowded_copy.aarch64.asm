
register_passed_struct_argument_after_a_crowded_copy.aarch64:	file format elf64-littleaarch64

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

<join_dirs>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	str	x8, [sp, #0x8]
               	ldr	x3, [sp, #0x8]
               	ldr	x0, [x0, #0x8]
               	ldr	x1, [x1, #0x8]
               	add	x0, x0, x1
               	cmp	x2, #0x0
               	cset	x1, ne
               	add	x0, x0, x1
               	stp	x5, x4, [x3]
               	str	x0, [x3, #0x10]
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<sink_dir>:
               	adrp	x1, <page>
               	ldr	x2, [x1, #0x70]
               	ldrsw	x0, [x0, #0x10]
               	add	x0, x2, x0
               	str	x0, [x1, #0x70]
               	ret

<keep_cache>:
               	adrp	x1, <page>
               	ldr	x2, [x1, #0x70]
               	ldr	x0, [x0, #0x8]
               	add	x0, x2, x0
               	str	x0, [x1, #0x70]
               	ret

<f>:
               	stp	x20, x21, [sp, #-0x160]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x150]
               	add	x29, sp, #0x150
               	str	x8, [sp, #0xb0]
               	ldr	x20, [sp, #0xb0]
               	mov	x24, x3
               	stp	x0, x1, [sp, #0x50]
               	ldr	x0, [x4]
               	add	x25, x0, x0, lsl #1
               	ldr	x0, [x4, #0x8]
               	add	x26, x0, x0, lsl #2
               	ldr	x0, [x4, #0x10]
               	lsl	x17, x0, #3
               	sub	x27, x17, x0
               	ldr	x0, [x4, #0x18]
               	add	x28, x0, x0, lsl #3
               	add	x0, sp, #0x78
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldr	x16, [x2, #0x30]
               	str	x16, [x0, #0x30]
               	add	x0, x0, #0x20
               	ldp	x21, x22, [x0]
               	ldp	w1, w23, [x0, #0x10]
               	stp	x21, x22, [sp, #0x60]
               	stp	w1, w23, [sp, #0x70]
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x58]
               	add	x0, sp, #0x60
               	blr	x1
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x50]
               	stp	x21, x22, [sp, #0xf0]
               	stp	w24, w23, [x29, #-0x50]
               	add	x0, sp, #0xf0
               	blr	x1
               	add	x0, sp, #0x78
               	add	x1, x0, #0x20
               	ldp	x2, x3, [x1]
               	ldp	w6, w7, [x1, #0x10]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x5, #0x1                // =1
               	adrp	x0, <page>
               	ldr	x9, [x0, #0x48]
               	add	x0, sp, #0x108
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	stp	x2, x3, [sp, #0x120]
               	stp	w6, w7, [x29, #-0x20]
               	ldp	x2, x3, [sp, #0x50]
               	add	x1, sp, #0x120
               	add	x8, sp, #0x138
               	blr	x9
               	ldr	x0, [sp, #0x138]
               	ldr	x1, [sp, #0x140]
               	ldr	x2, [sp, #0x148]
               	eor	x3, x25, x26
               	eor	x3, x3, x27
               	eor	x3, x3, x28
               	add	x2, x2, x3
               	stp	x0, x1, [x20]
               	str	x2, [x20, #0x10]
               	ldp	x29, x30, [sp, #0x150]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x160
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	add	x1, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	x16, [x0, #0x30]
               	str	x16, [x1, #0x30]
               	mov	x0, #0x0                // =0
               	add	x3, sp, #0x8
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	ldr	w16, [x2]
               	str	w16, [x3]
               	add	x2, sp, #0x48
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldr	x16, [x1, #0x30]
               	str	x16, [x2, #0x30]
               	mov	x1, x0
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	ldr	w3, [x3]
               	add	x8, sp, #0x30
               	bl	<addr>
               	ldp	x0, x3, [sp, #0x30]
               	ldr	x2, [sp, #0x40]
               	cmp	x0, #0x1
               	mov	x0, #0x0                // =0
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	cmp	x3, x1
               	cset	x1, eq
               	cmp	x2, #0x46
               	cset	x2, eq
               	cmp	x1, #0x0
               	csel	x1, x2, x0, ne
               	cbz	x1, <addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0xc
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, x0
               	b	<addr>
