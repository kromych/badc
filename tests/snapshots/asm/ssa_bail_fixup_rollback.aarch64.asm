
ssa_bail_fixup_rollback.aarch64:	file format elf64-littleaarch64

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

<core>:
               	mov	x1, #0x4d               // =77
               	strb	w1, [x0]
               	ret

<stream_xor>:
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, x0
               	mov	x0, #0x40               // =64
               	mov	x22, x4
               	stp	xzr, xzr, [sp, #0x20]
               	ldrb	w1, [x3]
               	strb	w1, [sp, #0x20]
               	ldrb	w1, [x3, #0x1]
               	strb	w1, [sp, #0x21]
               	ldrb	w1, [x3, #0x2]
               	strb	w1, [sp, #0x22]
               	ldrb	w1, [x3, #0x3]
               	strb	w1, [sp, #0x23]
               	ldrb	w1, [x3, #0x4]
               	strb	w1, [sp, #0x24]
               	ldrb	w1, [x3, #0x5]
               	strb	w1, [sp, #0x25]
               	ldrb	w1, [x3, #0x6]
               	strb	w1, [sp, #0x26]
               	ldrb	w1, [x3, #0x7]
               	strb	w1, [sp, #0x27]
               	add	x1, sp, #0x30
               	add	x23, x1, #0x40
               	add	x21, sp, #0x30
               	mov	x0, x21
               	mov	x2, x22
               	add	x1, sp, #0x20
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	mov	x3, #0x40               // =64
               	add	x0, x20, #0x40
               	cmp	x0, x21
               	cset	x0, ls
               	cmp	x23, x20
               	cset	x2, ls
               	orr	x0, x0, x2
               	cbz	x0, <addr>
               	mov	x1, #0x0                // =0
               	add	x0, x21, x1
               	ldr	q0, [x0]
               	add	x2, x20, x1
               	str	q0, [x2]
               	ldr	q0, [x0, #0x10]
               	str	q0, [x2, #0x10]
               	add	x1, x1, #0x20
               	cmp	x1, #0x40
               	b.ne	<addr>
               	mov	x1, x3
               	b	<addr>
               	ldrb	w0, [x21, x1]
               	strb	w0, [x20, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x40
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	add	x20, x20, #0x40
               	cmp	w0, #0x40
               	b.hs	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x1, sp, #0x10
               	mov	x0, #0x0                // =0
               	mov	x16, #0x100             // =256
               	movk	x16, #0x302, lsl #16
               	movk	x16, #0x504, lsl #32
               	movk	x16, #0x706, lsl #48
               	dup	v0.2d, x16
               	mov	x16, #0x908             // =2312
               	movk	x16, #0xb0a, lsl #16
               	movk	x16, #0xd0c, lsl #32
               	movk	x16, #0xf0e, lsl #48
               	fmov	d1, x16
               	mov	v0.d[1], v1.d[0]
               	movi	v1.16b, #0x10
               	str	q0, [x1, x0]
               	add	v0.16b, v0.16b, v1.16b
               	add	x0, x0, #0x10
               	cmp	x0, #0x20
               	b.ne	<addr>
               	add	x0, sp, #0x30
               	mov	x1, #0x0                // =0
               	mov	x2, #0x40               // =64
               	add	x3, sp, #0x8
               	add	x4, sp, #0x10
               	bl	<addr>
               	ldrb	w0, [sp, #0x30]
               	cmp	w0, #0x4d
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
