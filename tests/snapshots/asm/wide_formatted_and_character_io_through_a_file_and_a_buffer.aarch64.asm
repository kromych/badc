
wide_formatted_and_character_io_through_a_file_and_a_buffer.aarch64:	file format elf64-littleaarch64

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

<vformat>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	add	x1, x29, #0x20
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x28             // =-40
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	ldr	x2, [x29, #0x20]
               	mov	x4, sp
               	add	x3, sp, #0x20
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x4, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<vscan>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	add	x1, x29, #0x18
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x30             // =-48
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	mov	x3, sp
               	add	x2, sp, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<vfile_print>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	add	x1, x29, #0x18
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x30             // =-48
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	mov	x3, sp
               	add	x2, sp, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<vfile_scan>:
               	sub	sp, sp, #0xc0
               	str	x0, [sp]
               	str	x1, [sp, #0x8]
               	str	x2, [sp, #0x10]
               	str	x3, [sp, #0x18]
               	str	x4, [sp, #0x20]
               	str	x5, [sp, #0x28]
               	str	x6, [sp, #0x30]
               	str	x7, [sp, #0x38]
               	str	q0, [sp, #0x40]
               	str	q1, [sp, #0x50]
               	str	q2, [sp, #0x60]
               	str	q3, [sp, #0x70]
               	str	q4, [sp, #0x80]
               	str	q5, [sp, #0x90]
               	str	q6, [sp, #0xa0]
               	str	q7, [sp, #0xb0]
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	add	x1, x29, #0x18
               	mov	x16, x0
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x30             // =-48
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	ldp	x0, x1, [x29, #0x10]
               	mov	x3, sp
               	add	x2, sp, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	bl	<addr>
               	mov	x1, sp
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	add	sp, sp, #0xc0
               	ret

<file>:
               	str	x20, [sp, #-0x90]!
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	bl	<addr>
               	mov	x20, x0
               	mov	x1, #0x0                // =0
               	str	w1, [sp, #0x10]
               	str	w1, [sp, #0x18]
               	cbnz	x20, <addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x20
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	b.gt	<addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x0, x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x7                // =7
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x8
               	b.ne	<addr>
               	mov	x0, x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x1, x20
               	mov	x0, #0x78               // =120
               	bl	<addr>
               	mov	w0, w0
               	cmp	x0, #0x78
               	b.ne	<addr>
               	mov	x1, x20
               	mov	x0, #0x79               // =121
               	bl	<addr>
               	mov	w0, w0
               	cmp	x0, #0x79
               	b.ne	<addr>
               	mov	x1, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	tbz	x0, #0x3f, <addr>
               	mov	x0, #0xd                // =13
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x10
               	add	x3, sp, #0x20
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x2
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	add	x0, sp, #0x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xe                // =14
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	w0, w0
               	cmp	x0, #0xa
               	b.ne	<addr>
               	mov	x0, x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x18
               	bl	<addr>
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x18]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	w0, w0
               	cmp	x0, #0x78
               	b.ne	<addr>
               	mov	x1, x20
               	mov	x0, #0x78               // =120
               	bl	<addr>
               	mov	w0, w0
               	cmp	x0, #0x78
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x2, x20
               	add	x0, sp, #0x40
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	cbz	x0, <addr>
               	add	x0, sp, #0x40
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x20
               	bl	<addr>
               	mov	w0, w0
               	mov	x17, #0xffffffff        // =4294967295
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #0x11               // =17
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x20, [sp], #0x90
               	ret

<strings_and_conversions>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x70
               	add	x0, sp, #0x30
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	str	xzr, [sp, #0x20]
               	add	x1, sp, #0x28
               	str	xzr, [x1]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	mov	x1, x0
               	add	x0, sp, #0x30
               	cmp	x1, x0
               	b.ne	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cmp	x0, #0x3
               	b.ne	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cmp	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0xc
               	cmp	x1, x2
               	b.ne	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x1, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x2, x0, #0x2c
               	cmp	x1, x2
               	b.ne	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x20
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	mov	x17, #-0x1a00           // =-6656
               	movk	x17, #0xe78e, lsl #16
               	movk	x17, #0xfffd, lsl #32
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	ldr	w0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	cmn	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	add	x1, sp, #0x20
               	bl	<addr>
               	fmov	s1, #2.50000000
               	fcmp	s0, s1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	ldr	w0, [x0]
               	cmp	w0, #0x78
               	b.ne	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp]
               	mov	x7, sp
               	add	x0, sp, #0x10
               	mov	x1, #0x3ffd000000000000 // =4610841593497255936
               	stp	xzr, x1, [sp, #0x10]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x19               // =25
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	add	x2, sp, #0x28
               	bl	<addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	add	x2, sp, #0x28
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x70
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xc0
               	str	wzr, [sp, #0x8]
               	str	wzr, [sp, #0x10]
               	str	xzr, [sp, #0x18]
               	add	x0, sp, #0x40
               	mov	x1, #0x20               // =32
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x2a               // =42
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	mov	x5, #0x7a               // =122
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x7
               	b.ne	<addr>
               	add	x0, sp, #0x40
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	cbnz	x0, <addr>
               	bl	<addr>
               	cbnz	w0, <addr>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xc0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x40
               	mov	x1, #0x4                // =4
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x3039             // =12345
               	bl	<addr>
               	sxtw	x0, w0
               	tbz	x0, #0x3f, <addr>
               	add	x0, sp, #0x40
               	mov	x1, #0x4                // =4
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x3, #0x7b               // =123
               	bl	<addr>
               	cmp	w0, #0x3
               	b.ne	<addr>
               	add	x0, sp, #0x40
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	add	x0, sp, #0x40
               	mov	x1, #0x20               // =32
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x4, #-0x7               // =-7
               	bl	<addr>
               	cmp	w0, #0x6
               	b.ne	<addr>
               	add	x0, sp, #0x40
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x8
               	add	x3, sp, #0x20
               	add	x4, sp, #0x18
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x3
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x8]
               	cmp	w0, #0x11
               	b.ne	<addr>
               	add	x0, sp, #0x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	d0, [sp, #0x18]
               	fmov	d1, #2.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	add	x2, sp, #0x8
               	add	x3, sp, #0x10
               	bl	<addr>
               	cmp	w0, #0x2
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x8]
               	cmp	w0, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	cmn	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
