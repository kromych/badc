
long_double_computes_in_its_format.aarch64:	file format elf64-littleaarch64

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

<sum>:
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
               	stp	x20, x21, [sp, #-0x70]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	add	x21, sp, #0x40
               	add	x0, x29, #0x10
               	mov	x16, x21
               	add	x17, x29, #0xd0
               	str	x17, [x16]
               	add	x17, x29, #0x50
               	str	x17, [x16, #0x8]
               	add	x17, x29, #0xd0
               	str	x17, [x16, #0x10]
               	mov	x17, #-0x38             // =-56
               	str	w17, [x16, #0x18]
               	mov	x17, #-0x80             // =-128
               	str	w17, [x16, #0x1c]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x22, sp, #0x20
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	mov	x20, #0x0               // =0
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.ge	<addr>
               	mov	x17, x21
               	str	x9, [sp, #-0x10]!
               	ldrsw	x16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.ge	<addr>
               	ldr	x9, [x17, #0x10]
               	add	x9, x9, x16
               	add	x16, x16, #0x10
               	str	w16, [x17, #0x1c]
               	cmp	x16, #0x0
               	b.gt	<addr>
               	mov	x16, x9
               	b	<addr>
               	ldr	x16, [x17]
               	add	x16, x16, #0xf
               	and	x16, x16, #0xfffffffffffffff0
               	add	x9, x16, #0x10
               	str	x9, [x17]
               	ldr	x9, [sp], #0x10
               	mov	x7, x16
               	ldr	q0, [x22]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	add	x20, x20, #0x1
               	ldrsw	x0, [x29, #0x10]
               	cmp	w20, w0
               	b.lt	<addr>
               	add	x0, sp, #0x40
               	add	x0, sp, #0x20
               	mov	x16, x0
               	ldr	q0, [x16]
               	ldp	x29, x30, [sp, #0x60]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x70
               	add	sp, sp, #0xc0
               	ret

<id>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	q0, [sp]
               	mov	x0, sp
               	mov	x16, x0
               	ldr	q0, [x16]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x20, x21, [sp, #-0xe0]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0xd0]
               	add	x29, sp, #0xd0
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x21, sp, #0x20
               	ldr	x0, [sp, #0x70]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x78]
               	str	x0, [sp, #0x28]
               	mov	x20, #0x1               // =1
               	add	x22, sp, #0x40
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	ldr	q0, [x21]
               	ldr	q1, [x22]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	ldr	x0, [sp, #0x70]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x78]
               	str	x0, [sp, #0x28]
               	add	x20, x20, #0x1
               	cmp	w20, #0x71
               	b.lt	<addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	add	x7, sp, #0x30
               	add	x0, sp, #0x70
               	mov	x1, #0x3f8f000000000000 // =4579879346059083776
               	stp	xzr, x1, [sp, #0x70]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	mov	x0, #0x3f8f000000000000 // =4579879346059083776
               	stp	xzr, x0, [sp, #0x30]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #0x999a             // =39322
               	movk	x0, #0x9999, lsl #16
               	movk	x0, #0x9999, lsl #32
               	movk	x0, #0x9999, lsl #48
               	str	x0, [sp, #0x40]
               	mov	x0, #0x9999             // =39321
               	movk	x0, #0x9999, lsl #16
               	movk	x0, #0x9999, lsl #32
               	movk	x0, #0x3ffb, lsl #48
               	str	x0, [sp, #0x48]
               	adrp	x16, <addr>
               	ldr	d0, [x16, #0x10]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cmp	w0, #0x0
               	cset	x0, ne
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	ldr	x0, [sp, #0x70]
               	str	x0, [sp, #0x30]
               	ldr	x0, [sp, #0x78]
               	str	x0, [sp, #0x38]
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x40
               	ldr	x0, [sp, #0x70]
               	str	x0, [sp, #0x40]
               	ldr	x0, [sp, #0x78]
               	str	x0, [sp, #0x48]
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	movi	d0, #0000000000000000
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	add	x7, sp, #0x20
               	add	x0, sp, #0x40
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x20
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	ldr	q0, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #-0x7fffffffffffffff // =-9223372036854775807
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	ldr	q0, [x7]
               	bl	<addr>
               	mov	x1, #-0x7fffffffffffffff // =-9223372036854775807
               	cmp	x0, x1
               	cset	x0, eq
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp, #0x50]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x58]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	ldr	x0, [sp, #0x70]
               	str	x0, [sp, #0x50]
               	ldr	x1, [sp, #0x78]
               	str	x1, [sp, #0x58]
               	add	x7, sp, #0x30
               	stp	x0, x1, [sp, #0x30]
               	add	x0, sp, #0x40
               	mov	x1, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x1, [sp, #0x40]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	ldr	x0, [sp, #0x70]
               	str	x0, [sp, #0x50]
               	ldr	x0, [sp, #0x78]
               	str	x0, [sp, #0x58]
               	add	x7, sp, #0x50
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	add	x22, sp, #0x60
               	ldr	x0, [sp, #0x20]
               	str	x0, [sp, #0x60]
               	ldr	x0, [sp, #0x28]
               	str	x0, [sp, #0x68]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x16, sp, #0x40
               	str	x16, [sp, #0x98]
               	ldp	x0, x1, [sp, #0x60]
               	add	x20, sp, #0xa0
               	stp	x0, x1, [sp, #0xa0]
               	add	x21, sp, #0x80
               	ldr	q0, [x20]
               	ldr	x16, [sp, #0x98]
               	ldr	q1, [x16]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x0, sp, #0x70
               	ldp	x16, x17, [x20]
               	stp	x16, x17, [x21]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x21]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x22
               	mov	x14, x20
               	mov	x15, x21
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	mov	x0, x16
               	cbz	x0, <addr>
               	add	x0, sp, #0x60
               	add	x7, sp, #0xb0
               	stp	xzr, xzr, [sp, #0xb0]
               	add	x1, sp, #0xc0
               	stp	xzr, xzr, [sp, #0xc0]
               	stp	x9, x10, [sp, #-0x40]!
               	stp	x11, x12, [sp, #0x10]
               	stp	x13, x14, [sp, #0x20]
               	str	x15, [sp, #0x30]
               	mov	x9, x0
               	mov	x14, x7
               	mov	x15, x1
               	ldp	x10, x11, [x14]
               	ldp	x12, x13, [x15]
               	caspal	x10, x11, x12, x13, [x9]
               	ldp	x12, x13, [x14]
               	cmp	x10, x12
               	ccmp	x11, x13, #0x0, eq
               	cset	x16, eq
               	b.eq	<addr>
               	stp	x10, x11, [x14]
               	ldr	x15, [sp, #0x30]
               	ldp	x13, x14, [sp, #0x20]
               	ldp	x11, x12, [sp, #0x10]
               	ldp	x9, x10, [sp], #0x40
               	add	x0, sp, #0x20
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0x40]
               	mov	x0, #0x7ffeffffffffffff // =9223090561878065151
               	str	x0, [sp, #0x48]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x50]
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0x30]
               	mov	x0, #0x7ffeffffffffffff // =9223090561878065151
               	str	x0, [sp, #0x38]
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #-0x1               // =-1
               	mov	x1, #0x7ffeffffffffffff // =9223090561878065151
               	stp	x0, x1, [sp, #0x50]
               	stp	x0, x1, [sp, #0x30]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x50
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #0x1000000000000    // =281474976710656
               	stp	xzr, x0, [sp, #0x30]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x40
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x1000000000000    // =281474976710656
               	stp	xzr, x0, [sp, #0x30]
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	str	q0, [sp, #0x70]
               	add	x7, sp, #0x70
               	add	x0, sp, #0x30
               	ldr	q0, [x0]
               	ldr	q1, [x7]
               	bl	<addr>
               	str	q0, [sp, #0x40]
               	add	x7, sp, #0x40
               	add	x0, sp, #0x70
               	mov	x1, #0x1000000000000    // =281474976710656
               	stp	xzr, x1, [sp, #0x70]
               	ldr	q0, [x7]
               	ldr	q1, [x0]
               	bl	<addr>
               	tbnz	w0, #0x1f, <addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xd0]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xe0
               	ret
