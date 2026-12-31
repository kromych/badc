
strtod_family_reads_c99s_subject_sequences.aarch64:	file format elf64-littleaarch64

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

<floats>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	s1, [x16, #0x288]
               	fcmp	s0, s1
               	b.ne	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fcmp	s0, s0
               	b.eq	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fmov	s1, #3.00000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	mov	x16, #0xff800000        // =4286578688
               	fmov	s1, w16
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	adrp	x16, <page>
               	ldr	s1, [x16, #0x28c]
               	fcmp	s0, s1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s1, w16
               	fcmp	s0, s1
               	b.ne	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	bl	<addr>
               	mov	x1, #0x0                // =0
               	str	w1, [x0]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	movi	d1, #0000000000000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	mov	x16, #0x800000          // =8388608
               	fmov	s1, w16
               	fcmp	s0, s1
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x20
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x800000000000     // =140737488355328
               	movk	x1, #0x4000, lsl #48
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	ldr	x0, [sp, #0x20]
               	ldrb	w0, [x0]
               	cmp	w0, #0x78
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x28
               	bl	<addr>
               	mov	x16, #0x1               // =1
               	fmov	s1, w16
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x28]
               	ldr	w0, [x0]
               	cmp	w0, #0x78
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x4002000000000000 // =4612248968380809216
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	d8, [sp, #-0xe0]!
               	stp	x20, x21, [sp, #0x10]
               	stp	x22, x23, [sp, #0x20]
               	str	x24, [sp, #0x30]
               	stp	x29, x30, [sp, #0xd0]
               	add	x29, sp, #0xd0
               	mov	x24, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x21, x0, x24, lsl #5
               	add	x23, sp, #0x50
               	ldr	x1, [x21]
               	mov	x0, x23
               	mov	x2, #0x20               // =32
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x3
               	b.ge	<addr>
               	ldrsw	x22, [x21, #0x8]
               	bl	<addr>
               	str	wzr, [x0]
               	cbnz	w20, <addr>
               	ldr	x0, [x21]
               	add	x1, sp, #0x48
               	bl	<addr>
               	fmov	d8, d0
               	ldr	x0, [sp, #0x48]
               	ldr	x1, [x21]
               	sub	x22, x0, x1
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x22
               	cset	x3, eq
               	ldr	x0, [x21, #0x10]
               	fmov	x2, d8
               	cmn	x0, #0x1
               	b.ne	<addr>
               	fcmp	d8, d8
               	cset	x0, ne
               	cbz	w0, <addr>
               	ldrsw	x0, [x21, #0x8]
               	cmp	w22, w0
               	b.ne	<addr>
               	cmp	w20, #0x2
               	b.ge	<addr>
               	ldrsw	x0, [x21, #0x18]
               	tbnz	w0, #0x1f, <addr>
               	cmp	w3, w0
               	b.eq	<addr>
               	b	<addr>
               	cmp	x2, x0
               	cset	x0, eq
               	b	<addr>
               	cmp	w20, #0x1
               	b.ne	<addr>
               	mov	x0, x23
               	add	x1, sp, #0x40
               	bl	<addr>
               	fmov	d8, d0
               	ldr	x0, [sp, #0x40]
               	sub	x0, x0, x23
               	asr	x22, x0, #2
               	b	<addr>
               	ldr	x0, [x21]
               	bl	<addr>
               	fmov	d8, d0
               	b	<addr>
               	add	x24, x24, #0x1
               	cmp	w24, #0x24
               	b.lo	<addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	add	x0, x0, #0xc8
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0xe0
               	ret
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0, #0x8]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0, #0x10]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0, #0x18]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	cbnz	x0, <addr>
               	mov	x20, #0x0               // =0
               	mov	x0, #0x1                // =1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbz	x20, <addr>
               	add	x0, x20, #0xdc
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0xe0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0xe0
               	ret
               	bl	<addr>
               	ldr	x0, [x0]
               	ldrb	w0, [x0]
               	cmp	w0, #0x2c
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0xc8
               	bl	<addr>
               	fmov	d1, #1.50000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	x0, [sp, #0xc8]
               	ldrb	w0, [x0]
               	cbz	x0, <addr>
               	mov	x20, #0x1               // =1
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0xc8
               	bl	<addr>
               	fmov	d1, #1.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	x0, [sp, #0xc8]
               	ldrb	w0, [x0]
               	cmp	w0, #0x2e
               	b.eq	<addr>
               	mov	x20, #0x2               // =2
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0xc8
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	x0, [sp, #0xc8]
               	ldrb	w0, [x0]
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	fmov	d1, #2.25000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x20, #0x3               // =3
               	b	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x0, x20, #0x1
               	add	x0, x0, x24, lsl #2
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x24, [sp, #0x30]
               	ldp	x22, x23, [sp, #0x20]
               	ldp	x20, x21, [sp, #0x10]
               	ldr	d8, [sp], #0xe0
               	ret
