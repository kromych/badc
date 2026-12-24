
register_passed_struct_argument_after_a_crowded_copy.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<join_dirs>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x50
               	str	x8, [sp, #0x18]
               	mov	x3, sp
               	stp	x5, x4, [sp]
               	ldr	x0, [x0, #0x8]
               	ldr	x1, [x1, #0x8]
               	add	x0, x0, x1
               	cmp	x2, #0x0
               	cset	x1, ne
               	add	x0, x0, x1
               	str	x0, [sp, #0x10]
               	mov	x16, x3
               	ldr	x17, [sp, #0x18]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldr	x0, [x16, #0x10]
               	str	x0, [x17, #0x10]
               	mov	x0, x17
               	add	sp, sp, #0x50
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
               	stp	x20, x21, [sp, #-0x150]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	stp	x29, x30, [sp, #0x140]
               	add	x29, sp, #0x140
               	str	x8, [sp, #0xa0]
               	mov	x23, x3
               	stp	x0, x1, [sp, #0x40]
               	ldr	x0, [x4]
               	add	x24, x0, x0, lsl #1
               	ldr	x0, [x4, #0x8]
               	add	x25, x0, x0, lsl #2
               	ldr	x0, [x4, #0x10]
               	lsl	x17, x0, #3
               	sub	x26, x17, x0
               	ldr	x0, [x4, #0x18]
               	add	x27, x0, x0, lsl #3
               	add	x0, sp, #0x68
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldr	x16, [x2, #0x30]
               	str	x16, [x0, #0x30]
               	add	x0, x0, #0x20
               	ldp	x20, x21, [x0]
               	ldp	w1, w22, [x0, #0x10]
               	stp	x20, x21, [sp, #0x50]
               	stp	w1, w22, [sp, #0x60]
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x58]
               	add	x0, sp, #0x50
               	blr	x1
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x50]
               	stp	x20, x21, [sp, #0xe0]
               	stp	w23, w22, [sp, #0xf0]
               	add	x0, sp, #0xe0
               	blr	x1
               	add	x0, sp, #0x68
               	add	x1, x0, #0x20
               	ldp	x2, x3, [x1]
               	ldp	w6, w7, [x1, #0x10]
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x5, #0x1                // =1
               	adrp	x0, <page>
               	ldr	x9, [x0, #0x48]
               	add	x0, sp, #0xf8
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	stp	x2, x3, [sp, #0x110]
               	stp	w6, w7, [x29, #-0x20]
               	ldp	x2, x3, [sp, #0x40]
               	add	x1, sp, #0x110
               	add	x8, sp, #0x128
               	blr	x9
               	add	x0, sp, #0x88
               	ldr	x1, [sp, #0x128]
               	str	x1, [sp, #0x88]
               	ldr	x1, [sp, #0x130]
               	str	x1, [sp, #0x90]
               	ldr	x1, [sp, #0x138]
               	str	x1, [sp, #0x98]
               	eor	x2, x24, x25
               	eor	x2, x2, x26
               	eor	x2, x2, x27
               	add	x1, x1, x2
               	str	x1, [sp, #0x98]
               	mov	x16, x0
               	ldr	x17, [sp, #0xa0]
               	ldp	x0, x1, [x16]
               	stp	x0, x1, [x17]
               	ldr	x0, [x16, #0x10]
               	str	x0, [x17, #0x10]
               	mov	x0, x17
               	ldp	x29, x30, [sp, #0x140]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x150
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
