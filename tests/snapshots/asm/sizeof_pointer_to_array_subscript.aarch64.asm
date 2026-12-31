
sizeof_pointer_to_array_subscript.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x3e8              // =1000
               	movk	x1, #0x3e9, lsl #16
               	str	w1, [x0]
               	mov	x1, #0x3ea              // =1002
               	movk	x1, #0x3eb, lsl #16
               	str	w1, [x0, #0x4]
               	mov	x1, #0x3ec              // =1004
               	movk	x1, #0x3ed, lsl #16
               	str	w1, [x0, #0x8]
               	mov	x1, #0x3ee              // =1006
               	movk	x1, #0x3ef, lsl #16
               	str	w1, [x0, #0xc]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [x3]
               	mov	x0, #0x2                // =2
               	movk	x0, #0x3, lsl #32
               	mov	x10, #0x3               // =3
               	str	x0, [x3, #0x8]
               	mov	x11, #0x4               // =4
               	mov	x0, #0x4                // =4
               	movk	x0, #0x64, lsl #32
               	str	x0, [x3, #0x10]
               	mov	x0, #0x65               // =101
               	movk	x0, #0x66, lsl #32
               	str	x0, [x3, #0x18]
               	mov	x0, #0x67               // =103
               	movk	x0, #0x68, lsl #32
               	str	x0, [x3, #0x20]
               	mov	x0, #0xc8               // =200
               	movk	x0, #0xc9, lsl #32
               	str	x0, [x3, #0x28]
               	mov	x0, #0xca               // =202
               	movk	x0, #0xcb, lsl #32
               	str	x0, [x3, #0x30]
               	mov	x0, #0xcc               // =204
               	str	w0, [x3, #0x38]
               	mov	x5, #0x0                // =0
               	mov	x6, #0x14               // =20
               	mov	x7, #0x64               // =100
               	mov	x0, x5
               	madd	x1, x0, x6, x3
               	ldrsw	x8, [x1]
               	mul	x2, x0, x7
               	cmp	w8, w2
               	b.ne	<addr>
               	mov	x12, #0x1               // =1
               	ldrsw	x8, [x1, #0x4]
               	add	x9, x2, #0x1
               	cmp	w8, w9
               	b.ne	<addr>
               	mov	x12, #0x2               // =2
               	ldrsw	x8, [x1, #0x8]
               	add	x9, x2, #0x2
               	cmp	w8, w9
               	b.ne	<addr>
               	ldrsw	x8, [x1, #0xc]
               	add	x9, x2, #0x3
               	cmp	w8, w9
               	b.ne	<addr>
               	ldrsw	x1, [x1, #0x10]
               	add	x2, x2, #0x4
               	cmp	w1, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	mov	x5, #0x0                // =0
               	mov	x6, #0x14               // =20
               	mov	x7, #0x64               // =100
               	mov	x0, x5
               	madd	x1, x0, x6, x3
               	ldrsw	x8, [x1]
               	mul	x2, x0, x7
               	cmp	w8, w2
               	b.ne	<addr>
               	mov	x12, #0x1               // =1
               	ldrsw	x8, [x1, #0x4]
               	add	x9, x2, #0x1
               	cmp	w8, w9
               	b.ne	<addr>
               	mov	x12, #0x2               // =2
               	ldrsw	x8, [x1, #0x8]
               	add	x9, x2, #0x2
               	cmp	w8, w9
               	b.ne	<addr>
               	ldrsw	x8, [x1, #0xc]
               	add	x9, x2, #0x3
               	cmp	w8, w9
               	b.ne	<addr>
               	ldrsw	x1, [x1, #0x10]
               	add	x2, x2, #0x4
               	cmp	w1, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	mov	x0, #0x100              // =256
               	strh	w0, [x4]
               	mov	x0, #0x302              // =770
               	strh	w0, [x4, #0x2]
               	mov	x0, #0x504              // =1284
               	strh	w0, [x4, #0x4]
               	mov	x0, #0x706              // =1798
               	strh	w0, [x4, #0x6]
               	mov	x0, #0x908              // =2312
               	strh	w0, [x4, #0x8]
               	mov	x0, #0xb0a              // =2826
               	strh	w0, [x4, #0xa]
               	mov	x0, #0xd0c              // =3340
               	strh	w0, [x4, #0xc]
               	mov	x0, #0xf0e              // =3854
               	strh	w0, [x4, #0xe]
               	mov	x0, #0x1110             // =4368
               	strh	w0, [x4, #0x10]
               	mov	x0, #0x1312             // =4882
               	strh	w0, [x4, #0x12]
               	mov	x0, #0x1514             // =5396
               	strh	w0, [x4, #0x14]
               	mov	x0, #0x1716             // =5910
               	strh	w0, [x4, #0x16]
               	mov	x3, #0x0                // =0
               	mov	x6, #0xc                // =12
               	mov	x2, x3
               	mul	x0, x2, x6
               	ldrb	w1, [x4, x0]
               	cmp	w1, w0
               	b.ne	<addr>
               	mov	x5, #0x1                // =1
               	add	x1, x4, x0
               	ldrb	w7, [x1, #0x1]
               	add	x8, x0, #0x1
               	cmp	w7, w8
               	b.ne	<addr>
               	mov	x9, #0x2                // =2
               	ldrb	w7, [x1, #0x2]
               	add	x8, x0, #0x2
               	cmp	w7, w8
               	b.ne	<addr>
               	mov	x10, #0x3               // =3
               	ldrb	w7, [x1, #0x3]
               	add	x8, x0, #0x3
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x1, #0x4]
               	add	x8, x0, #0x4
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x1, #0x5]
               	add	x8, x0, #0x5
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x1, #0x6]
               	add	x8, x0, #0x6
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x1, #0x7]
               	add	x8, x0, #0x7
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x1, #0x8]
               	add	x8, x0, #0x8
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w7, [x1, #0x9]
               	add	x8, x0, #0x9
               	cmp	w7, w8
               	b.ne	<addr>
               	ldrb	w5, [x1, #0xa]
               	add	x7, x0, #0xa
               	cmp	w5, w7
               	b.ne	<addr>
               	ldrb	w1, [x1, #0xb]
               	add	x0, x0, #0xb
               	cmp	w1, w0
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x2
               	b.lt	<addr>
               	mov	x5, #0x0                // =0
               	mov	x8, #0xc                // =12
               	mov	x2, x5
               	mul	x1, x2, x8
               	ldrb	w0, [x4, x1]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x6, #0x1                // =1
               	add	x0, x4, x1
               	ldrb	w3, [x0, #0x1]
               	add	x7, x1, #0x1
               	cmp	w3, w7
               	b.ne	<addr>
               	mov	x7, #0x2                // =2
               	ldrb	w3, [x0, #0x2]
               	add	x9, x1, #0x2
               	cmp	w3, w9
               	b.ne	<addr>
               	mov	x11, #0x3               // =3
               	ldrb	w3, [x0, #0x3]
               	add	x9, x1, #0x3
               	cmp	w3, w9
               	b.ne	<addr>
               	ldrb	w9, [x0, #0x4]
               	add	x3, x1, #0x4
               	cmp	w9, w3
               	b.ne	<addr>
               	ldrb	w9, [x0, #0x5]
               	add	x10, x3, #0x1
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrb	w9, [x0, #0x6]
               	add	x10, x3, #0x2
               	cmp	w9, w10
               	b.ne	<addr>
               	ldrb	w9, [x0, #0x7]
               	add	x3, x3, #0x3
               	cmp	w9, w3
               	b.ne	<addr>
               	ldrb	w3, [x0, #0x8]
               	add	x1, x1, #0x8
               	cmp	w3, w1
               	b.ne	<addr>
               	ldrb	w3, [x0, #0x9]
               	add	x9, x1, #0x1
               	cmp	w3, w9
               	b.ne	<addr>
               	ldrb	w3, [x0, #0xa]
               	add	x6, x1, #0x2
               	cmp	w3, w6
               	b.ne	<addr>
               	ldrb	w0, [x0, #0xb]
               	add	x1, x1, #0x3
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x2
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x5, x7
               	mov	x6, x11
               	add	x0, x2, x2, lsl #1
               	lsl	x0, x0, #2
               	add	x0, x0, #0x6e
               	add	x0, x0, x5, lsl #2
               	add	x0, x0, x6
               	ret
               	mov	x5, x7
               	mov	x6, x7
               	b	<addr>
               	mov	x5, x7
               	b	<addr>
               	mov	x6, x5
               	mov	x5, x7
               	b	<addr>
               	mov	x5, x6
               	mov	x6, x11
               	b	<addr>
               	mov	x5, x6
               	mov	x6, x7
               	b	<addr>
               	mov	x5, x6
               	b	<addr>
               	mov	x16, x6
               	mov	x6, x5
               	mov	x5, x16
               	b	<addr>
               	mov	x6, x11
               	b	<addr>
               	mov	x6, x7
               	b	<addr>
               	mov	x6, x5
               	b	<addr>
               	mov	x3, x9
               	mov	x5, x10
               	add	x0, x2, x2, lsl #1
               	lsl	x0, x0, #2
               	add	x0, x0, #0x50
               	add	x0, x0, x3, lsl #2
               	add	x0, x0, x5
               	ret
               	mov	x3, x9
               	mov	x5, x9
               	b	<addr>
               	mov	x3, x9
               	b	<addr>
               	mov	x5, x3
               	mov	x3, x9
               	b	<addr>
               	mov	x3, x5
               	mov	x5, x10
               	b	<addr>
               	mov	x3, x5
               	mov	x5, x9
               	b	<addr>
               	mov	x3, x5
               	b	<addr>
               	mov	x16, x5
               	mov	x5, x3
               	mov	x3, x16
               	b	<addr>
               	mov	x5, x10
               	b	<addr>
               	mov	x5, x9
               	b	<addr>
               	mov	x5, x3
               	b	<addr>
               	mov	x5, x11
               	add	x0, x0, x0, lsl #2
               	add	x0, x0, #0x3c
               	add	x0, x0, x5
               	ret
               	mov	x5, x10
               	b	<addr>
               	mov	x5, x12
               	b	<addr>
               	mov	x5, x12
               	b	<addr>
               	mov	x5, x11
               	add	x0, x0, x0, lsl #2
               	add	x0, x0, #0x28
               	add	x0, x0, x5
               	ret
               	mov	x5, x10
               	b	<addr>
               	mov	x5, x12
               	b	<addr>
               	mov	x5, x12
               	b	<addr>
