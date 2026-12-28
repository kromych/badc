
nested_iterator_loops.aarch64:	file format elf64-littleaarch64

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
               	mov	x11, #0x0               // =0
               	mov	x13, #0x7               // =7
               	mov	x8, #0x5556             // =21846
               	movk	x8, #0x5555, lsl #16
               	movk	x8, #0x5555, lsl #32
               	movk	x8, #0x5555, lsl #48
               	adrp	x12, <page>
               	str	x11, [x12, #0x20]
               	ldr	x9, [x12, #0x20]
               	mov	x3, #0x0                // =0
               	mov	x4, #-0x1               // =-1
               	add	x5, x9, #0x2
               	mov	x2, x3
               	cmp	x3, x9
               	b.ge	<addr>
               	add	x10, x3, #0x1
               	mov	x0, x3
               	cmp	x0, x5
               	b.ge	<addr>
               	add	x4, x0, #0x1
               	add	x2, x2, x2, lsl #1
               	madd	x2, x0, x3, x2
               	mov	x16, x4
               	mov	x4, x0
               	mov	x0, x16
               	cmp	x0, x5
               	b.lt	<addr>
               	add	x0, x0, x4
               	add	x2, x2, x0
               	mov	x3, x10
               	cmp	x3, x9
               	b.lt	<addr>
               	madd	x9, x2, x13, x3
               	mov	x3, #0x0                // =0
               	add	x5, x11, #0x2
               	mov	x4, #-0x1               // =-1
               	mov	x2, x3
               	cmp	x3, x11
               	b.ge	<addr>
               	mov	x0, x3
               	cmp	x0, x5
               	b.ge	<addr>
               	add	x2, x2, x2, lsl #1
               	madd	x2, x0, x3, x2
               	add	x4, x0, #0x1
               	mov	x16, x4
               	mov	x4, x0
               	mov	x0, x16
               	cmp	x0, x5
               	b.lt	<addr>
               	add	x0, x5, x4
               	add	x2, x2, x0
               	add	x3, x3, #0x1
               	cmp	x3, x11
               	b.lt	<addr>
               	madd	x0, x2, x13, x11
               	cmp	x9, x0
               	b.ne	<addr>
               	ldr	x10, [x12, #0x20]
               	mov	x9, #0x0                // =0
               	mov	x3, x9
               	mov	x5, x9
               	cmp	x5, x10
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	cbz	w0, <addr>
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x4, #0x0                // =0
               	mov	x0, x4
               	cmp	x0, x7
               	b.lt	<addr>
               	mov	x2, x4
               	cbz	w2, <addr>
               	cmp	w2, #0x1
               	b.ne	<addr>
               	eor	x3, x3, x1
               	cmp	x0, x7
               	b.ge	<addr>
               	b	<addr>
               	cmp	x1, #0x7
               	b.eq	<addr>
               	madd	x2, x1, x9, x7
               	add	x3, x3, x2
               	cmp	x0, x7
               	b.ge	<addr>
               	add	x1, x0, #0x1
               	umulh	x2, x0, x8
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cmp	w2, #0x1
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x2, x16, x17, eq
               	mov	x16, x1
               	mov	x1, x0
               	mov	x0, x16
               	cbnz	w2, <addr>
               	add	x3, x3, x3, lsl #2
               	add	x2, x3, x2
               	add	x3, x2, x0
               	cmp	x5, x10
               	b.ge	<addr>
               	add	x2, x5, #0x1
               	umulh	x0, x5, x8
               	add	x0, x0, x0, lsl #1
               	sub	x0, x5, x0
               	cmp	w0, #0x1
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, eq
               	mov	x7, x5
               	mov	x5, x2
               	cbnz	w0, <addr>
               	add	x9, x9, #0x1
               	cmp	w9, #0x4
               	b.lt	<addr>
               	mov	x10, #0x0               // =0
               	mov	x2, x10
               	mov	x5, x10
               	b	<addr>
               	add	x5, x5, #0x1
               	cmp	x5, x11
               	b.ge	<addr>
               	umulh	x0, x5, x8
               	add	x0, x0, x0, lsl #1
               	sub	x0, x5, x0
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x6, #0x0                // =0
               	mov	x4, x6
               	mov	x0, x6
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x5
               	b.ge	<addr>
               	umulh	x9, x0, x8
               	add	x9, x9, x9, lsl #1
               	sub	x9, x0, x9
               	cmp	w9, #0x1
               	b.ne	<addr>
               	cmp	x0, #0x7
               	csel	x4, x6, x4, eq
               	eor	x2, x2, x0
               	b	<addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	madd	x9, x0, x10, x5
               	add	x2, x2, x9
               	b	<addr>
               	mov	x4, #0x1                // =1
               	add	x2, x2, x2, lsl #2
               	cmp	x4, #0x0
               	mov	x16, #0x3               // =3
               	csel	x4, x16, xzr, ne
               	add	x2, x2, x4
               	add	x2, x2, x0
               	b	<addr>
               	add	x10, x10, #0x1
               	cmp	w10, #0x4
               	b.lt	<addr>
               	cmp	x3, x2
               	b.ne	<addr>
               	ldr	x5, [x12, #0x20]
               	mov	x4, #0x0                // =0
               	mov	x2, x4
               	cmp	x4, x5
               	b.ge	<addr>
               	tbz	w4, #0x0, <addr>
               	ldr	x0, [x12, #0x20]
               	cmp	x0, #0x5
               	b.ge	<addr>
               	add	x2, x2, x2, lsl #1
               	add	x2, x2, x0
               	add	x0, x0, #0x1
               	cmp	x0, #0x5
               	b.lt	<addr>
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	add	x2, x2, x0
               	add	x4, x4, #0x1
               	cmp	x4, x5
               	b.lt	<addr>
               	mov	x6, #0x0                // =0
               	mov	x3, x6
               	cmp	x6, x11
               	b.ge	<addr>
               	tst	x6, #0x1
               	csel	x4, x11, xzr, ne
               	mov	x0, x4
               	cmp	w0, #0x5
               	b.ge	<addr>
               	add	x3, x3, x3, lsl #1
               	add	x3, x3, x0
               	add	x0, x0, #0x1
               	cmp	w0, #0x5
               	b.lt	<addr>
               	cmp	w4, #0x5
               	mov	x16, #0x5               // =5
               	csel	x0, x16, x4, lt
               	add	x3, x3, x0
               	add	x6, x6, #0x1
               	cmp	x6, x11
               	b.lt	<addr>
               	cmp	x2, x3
               	b.ne	<addr>
               	add	x11, x11, #0x1
               	cmp	w11, #0xc
               	b.lt	<addr>
               	adrp	x0, <page>
               	mov	x1, #0xb                // =11
               	str	x1, [x0, #0x20]
               	ldr	x3, [x0, #0x20]
               	mov	x4, #0x7                // =7
               	mov	x5, #0x60               // =96
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x0, #0x0                // =0
               	madd	x1, x0, x5, x6
               	mul	x2, x0, x4
               	scvtf	d0, x2
               	str	d0, [x1]
               	add	x7, x2, #0x5
               	scvtf	d0, x7
               	str	d0, [x1, #0x8]
               	add	x7, x2, #0xa
               	scvtf	d0, x7
               	str	d0, [x1, #0x10]
               	add	x7, x2, #0xf
               	scvtf	d0, x7
               	str	d0, [x1, #0x18]
               	add	x7, x2, #0x14
               	scvtf	d0, x7
               	str	d0, [x1, #0x20]
               	add	x2, x2, #0x19
               	scvtf	d0, x2
               	str	d0, [x1, #0x28]
               	madd	x1, x0, x5, x6
               	mul	x2, x0, x4
               	add	x7, x2, #0x1e
               	scvtf	d0, x7
               	str	d0, [x1, #0x30]
               	add	x7, x2, #0x23
               	scvtf	d0, x7
               	str	d0, [x1, #0x38]
               	add	x7, x2, #0x28
               	scvtf	d0, x7
               	str	d0, [x1, #0x40]
               	add	x7, x2, #0x2d
               	scvtf	d0, x7
               	str	d0, [x1, #0x48]
               	add	x7, x2, #0x32
               	scvtf	d0, x7
               	str	d0, [x1, #0x50]
               	add	x2, x2, #0x37
               	scvtf	d0, x2
               	str	d0, [x1, #0x58]
               	add	x0, x0, #0x1
               	cmp	w0, #0xc
               	b.lt	<addr>
               	mov	x5, #0x1                // =1
               	mov	x8, #0x60               // =96
               	adrp	x11, <page>
               	add	x11, x11, <lo12>
               	adrp	x9, <page>
               	add	x9, x9, <lo12>
               	cmp	x5, x3
               	b.ge	<addr>
               	add	x10, x5, #0x1
               	mov	x0, #0x1                // =1
               	mul	x1, x5, x8
               	add	x4, x11, x1
               	add	x2, x9, x1
               	sub	x1, x5, #0x1
               	madd	x5, x1, x8, x9
               	madd	x6, x10, x8, x9
               	cmp	x0, x3
               	b.ge	<addr>
               	add	x1, x0, #0x1
               	sub	x7, x0, #0x1
               	ldr	d0, [x2, x7, lsl #3]
               	ldr	d1, [x2, x1, lsl #3]
               	fadd	d0, d0, d1
               	ldr	d1, [x5, x0, lsl #3]
               	ldr	d2, [x6, x0, lsl #3]
               	fmadd	d0, d1, d2, d0
               	str	d0, [x4, x0, lsl #3]
               	mov	x0, x1
               	cmp	x0, x3
               	b.lt	<addr>
               	mov	x5, x10
               	cmp	x5, x3
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	mov	x6, #0xc                // =12
               	mov	x7, #0x60               // =96
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	movi	d4, #0000000000000000
               	mul	x4, x0, x7
               	add	x1, x3, x4
               	ldr	d0, [x1]
               	mul	x2, x0, x6
               	add	x5, x2, #0x1
               	scvtf	d1, x5
               	fmadd	d0, d0, d1, d4
               	ldr	d1, [x1, #0x8]
               	add	x5, x5, #0x1
               	scvtf	d2, x5
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x1, #0x10]
               	add	x5, x2, #0x2
               	add	x5, x5, #0x1
               	scvtf	d2, x5
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x1, #0x18]
               	add	x5, x2, #0x3
               	add	x5, x5, #0x1
               	scvtf	d2, x5
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x1, #0x20]
               	add	x5, x2, #0x4
               	add	x5, x5, #0x1
               	scvtf	d2, x5
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x1, #0x28]
               	add	x1, x2, #0x5
               	add	x1, x1, #0x1
               	scvtf	d2, x1
               	fmadd	d0, d1, d2, d0
               	add	x1, x3, x4
               	ldr	d1, [x1, #0x30]
               	mul	x1, x0, x6
               	add	x2, x1, #0x6
               	add	x2, x2, #0x1
               	scvtf	d2, x2
               	fmadd	d0, d1, d2, d0
               	madd	x2, x0, x7, x3
               	ldr	d1, [x2, #0x38]
               	add	x4, x1, #0x7
               	add	x4, x4, #0x1
               	scvtf	d2, x4
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x2, #0x40]
               	add	x4, x1, #0x8
               	add	x4, x4, #0x1
               	scvtf	d2, x4
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x2, #0x48]
               	add	x4, x1, #0x9
               	add	x4, x4, #0x1
               	scvtf	d2, x4
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x2, #0x50]
               	add	x4, x1, #0xa
               	add	x4, x4, #0x1
               	scvtf	d2, x4
               	fmadd	d0, d1, d2, d0
               	ldr	d1, [x2, #0x58]
               	add	x1, x1, #0xb
               	add	x1, x1, #0x1
               	scvtf	d2, x1
               	fmadd	d4, d1, d2, d0
               	add	x0, x0, #0x1
               	cmp	w0, #0xc
               	b.lt	<addr>
               	mov	x6, #0x7                // =7
               	mov	x7, #0xc                // =12
               	mov	x5, #0x1                // =1
               	movi	d0, #0000000000000000
               	mul	x2, x5, x6
               	mul	x3, x5, x7
               	mov	x0, #0x1                // =1
               	add	x1, x0, x0, lsl #2
               	add	x1, x1, x2
               	lsl	x4, x1, #1
               	scvtf	d1, x4
               	sub	x4, x1, #0x7
               	scvtf	d2, x4
               	add	x1, x1, #0x7
               	scvtf	d3, x1
               	fmadd	d1, d2, d3, d1
               	add	x1, x3, x0
               	add	x1, x1, #0x1
               	scvtf	d2, x1
               	fmadd	d0, d1, d2, d0
               	add	x0, x0, #0x1
               	cmp	w0, #0xb
               	b.lt	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0xb
               	b.lt	<addr>
               	fcmp	d4, d0
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x3                // =3
               	ret
               	mov	x0, #0x2                // =2
               	ret
               	mov	x0, #0x1                // =1
               	ret
