
read_before_store_promotes.aarch64:	file format elf64-littleaarch64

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

<fp_maybe>:
               	movi	d0, #0000000000000000
               	fmov	d1, #1.50000000
               	cmp	w0, #0x0
               	fcsel	d0, d1, d0, ne
               	fmov	d1, #2.50000000
               	cmp	w0, #0x0
               	fcsel	d0, d0, d1, ne
               	ret

<f32_maybe>:
               	movi	d0, #0000000000000000
               	fmov	s1, #0.25000000
               	cmp	w0, #0x0
               	fcsel	s0, s1, s0, ne
               	fmov	s1, #0.50000000
               	cmp	w0, #0x0
               	fcsel	s0, s0, s1, ne
               	ret

<probe>:
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	w2, w2
               	ldrh	w2, [x3, x2, lsl #1]
               	cbz	w2, <addr>
               	mov	x0, #0x14               // =20
               	sub	x0, x0, x2
               	and	x0, x0, #0xffff
               	cmp	w0, w1
               	b.hi	<addr>
               	and	x2, x2, #0xf
               	cmp	w2, #0x9
               	b.eq	<addr>
               	ldrh	w2, [x3, x2, lsl #1]
               	cbnz	w2, <addr>
               	mov	x0, #0x0                // =0
               	ret
               	ret

<make>:
               	mov	x0, #0x28               // =40
               	ret

<field_of_result>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x14               // =20
               	bl	<addr>
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	fmov	d1, #1.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	fmov	s1, #0.25000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	fmov	s1, #0.50000000
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x14               // =20
               	mov	x1, #0x1e               // =30
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	cmp	w0, #0xb
               	b.ne	<addr>
               	mov	x0, #0x14               // =20
               	mov	x1, #0x5                // =5
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x14               // =20
               	mov	x1, #0x1e               // =30
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x14               // =20
               	bl	<addr>
               	cmp	w0, #0x29
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
