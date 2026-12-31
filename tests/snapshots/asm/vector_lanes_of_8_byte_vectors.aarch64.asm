
vector_lanes_of_8_byte_vectors.aarch64:	file format elf64-littleaarch64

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

<read_b>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	add	v0.8b, v0.8b, v1.8b
               	add	x1, sp, #0x8
               	str	d0, [sp, #0x8]
               	and	x0, x0, #0x7
               	ldrsb	x0, [x1, x0]
               	ldrsb	x1, [sp, #0xf]
               	add	x0, x0, x1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<write_h>:
               	mov	x0, #-0x7               // =-7
               	sub	v0.4h, v0.4h, v1.4h
               	mov	v0.h[2], w0
               	ret

<read_s>:
               	mov	x0, v0.d[0]
               	mov	x17, #0x1               // =1
               	movk	x17, #0x2, lsl #32
               	eor	x0, x0, x17
               	lsr	x0, x0, #32
               	ret

<main>:
               	stp	d8, d9, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	adrp	x0, <page>
               	ldr	d8, [x0]
               	adrp	x0, <page>
               	ldr	d9, [x0, #0x8]
               	fmov	d0, d8
               	fmov	d1, d9
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	cmp	w0, #0xab
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret
               	fmov	d0, d8
               	fmov	d1, d9
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	cmp	w0, #0x8a
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x10]
               	adrp	x0, <page>
               	ldr	d1, [x0, #0x18]
               	mov	x0, #-0x7               // =-7
               	bl	<addr>
               	fmov	d8, d0
               	smov	x0, v8.h[0]
               	cmp	x0, #0x63
               	b.ne	<addr>
               	smov	x0, v8.h[1]
               	cmp	x0, #0xc6
               	b.ne	<addr>
               	smov	x0, v8.h[2]
               	cmn	x0, #0x7
               	b.ne	<addr>
               	smov	x0, v8.h[3]
               	cmn	x0, #0x194
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret
               	adrp	x0, <page>
               	ldr	d0, [x0, #0x20]
               	bl	<addr>
               	mov	x17, #0x2               // =2
               	movk	x17, #0x8000, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret
               	smov	x0, v8.h[3]
               	sxth	x0, w0
               	cmn	w0, #0x194
               	b.ne	<addr>
               	smov	x0, v8.h[1]
               	cmp	x0, #0xc6
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldp	d8, d9, [sp], #0x20
               	ret
