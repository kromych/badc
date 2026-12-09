
msghdr_control_messages_round_trip.aarch64:	file format elf64-littleaarch64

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

<ipv6_pktinfo>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x100
               	str	x20, [sp]
               	mov	x0, #0x1c               // =28
               	str	w0, [sp, #0x28]
               	mov	x0, #0x36               // =54
               	strb	w0, [sp, #0x30]
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x38]
               	mov	x0, #0xa                // =10
               	mov	x1, #0x2                // =2
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x0
               	b.ge	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x61
               	mov	x17, #0x14              // =20
               	csel	x0, xzr, x17, eq
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xa                // =10
               	str	xzr, [sp, #0x70]
               	mov	x1, #0x100000000000000  // =72057594037927936
               	str	wzr, [sp, #0x80]
               	str	x0, [sp, #0x68]
               	str	x1, [sp, #0x78]
               	mov	x0, x20
               	add	x1, sp, #0x68
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, x20
               	bl	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x63
               	mov	x17, #0x15              // =21
               	csel	x0, xzr, x17, eq
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x20
               	add	x1, sp, #0x68
               	add	x2, sp, #0x28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x16               // =22
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x20
               	mov	x1, #0x29               // =41
               	mov	x2, #0x31               // =49
               	add	x3, sp, #0x38
               	mov	x4, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x17               // =23
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x20
               	add	x1, sp, #0x30
               	mov	x2, #0x1                // =1
               	mov	x3, #0x0                // =0
               	add	x4, sp, #0x68
               	mov	x5, #0x1c               // =28
               	bl	<addr>
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x18               // =24
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x40
               	add	x0, sp, #0x30
               	str	x0, [sp, #0x40]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x48]
               	mov	x2, #0x0                // =0
               	str	x2, [sp, #0x88]
               	str	x2, [sp, #0x90]
               	str	x2, [sp, #0xb8]
               	str	x1, [sp, #0x98]
               	str	x0, [sp, #0xa0]
               	add	x0, sp, #0xc0
               	str	x0, [sp, #0xa8]
               	mov	x0, #0x40               // =64
               	str	x0, [sp, #0xb0]
               	mov	x0, x20
               	add	x1, sp, #0x88
               	bl	<addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x30]
               	cmp	w0, #0x36
               	b.eq	<addr>
               	mov	x0, #0x19               // =25
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0xb0]
               	cmp	x0, #0x10
               	b.lo	<addr>
               	ldr	x0, [sp, #0xa8]
               	mov	x1, #0x0                // =0
               	b	<addr>
               	str	x1, [sp, #0x18]
               	mov	x1, x0
               	add	x0, sp, #0x88
               	bl	<addr>
               	ldr	x1, [sp, #0x18]
               	cbz	x0, <addr>
               	ldrsw	x2, [x0, #0x8]
               	cmp	w2, #0x29
               	b.ne	<addr>
               	ldrsw	x2, [x0, #0xc]
               	cmp	w2, #0x32
               	b.ne	<addr>
               	ldr	x1, [x0]
               	cmp	x1, #0x24
               	b.ne	<addr>
               	add	x1, sp, #0x50
               	add	x2, x0, #0x10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	w16, [x2, #0x10]
               	str	w16, [x1, #0x10]
               	mov	x1, #0x0                // =0
               	ldr	w2, [x0, #0x10]
               	cbnz	w2, <addr>
               	ldr	w2, [x0, #0x14]
               	cmp	w2, #0x0
               	cset	x2, eq
               	cbz	x2, <addr>
               	ldr	w2, [sp, #0x58]
               	cmp	w2, #0x0
               	cset	x2, eq
               	cbz	x2, <addr>
               	ldrb	w2, [sp, #0x5c]
               	cmp	w2, #0x0
               	cset	x2, eq
               	cbz	x2, <addr>
               	ldrb	w2, [sp, #0x5d]
               	cmp	w2, #0x0
               	cset	x2, eq
               	cbz	x2, <addr>
               	ldrb	w2, [sp, #0x5e]
               	cmp	w2, #0x0
               	cset	x2, eq
               	cbz	x2, <addr>
               	ldrb	w2, [sp, #0x5f]
               	cmp	w2, #0x1
               	cset	x2, eq
               	cbz	x2, <addr>
               	ldr	w1, [sp, #0x60]
               	cmp	w1, #0x0
               	cset	x1, hi
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	mov	x0, #0x1a               // =26
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	x1, [sp, #0x18]
               	mov	x0, x20
               	bl	<addr>
               	ldr	x1, [sp, #0x18]
               	cmp	x1, #0x0
               	mov	x17, #0x1b              // =27
               	csel	x0, xzr, x17, ne
               	ldr	x20, [sp]
               	add	sp, sp, #0x100
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0x120]!
               	stp	x29, x30, [sp, #0x110]
               	add	x29, sp, #0x110
               	mov	x0, #0x2                // =2
               	mov	x1, #0x1                // =1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x0
               	b.lt	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x110]
               	ldp	x20, x21, [sp], #0x120
               	ret
               	mov	x0, x20
               	bl	<addr>
               	mov	x0, #0x10               // =16
               	str	w0, [sp, #0x28]
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x40]
               	mov	x0, #0x2                // =2
               	mov	x1, #0x2                // =2
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	mov	x21, x0
               	mov	x0, #0x2                // =2
               	str	xzr, [sp, #0x50]
               	str	x0, [sp, #0x48]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7f00, lsl #16
               	bl	<addr>
               	str	w0, [sp, #0x4c]
               	cmp	w21, #0x0
               	b.lt	<addr>
               	mov	x0, x21
               	add	x1, sp, #0x48
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x110]
               	ldp	x20, x21, [sp], #0x120
               	ret
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x110]
               	ldp	x20, x21, [sp], #0x120
               	ret
               	mov	x0, #-0x1               // =-1
               	str	w0, [sp, #0x50]
               	mov	x0, #0x72               // =114
               	strb	w0, [sp, #0x60]
               	mov	x2, #0x0                // =0
               	strb	w2, [sp, #0x70]
               	mov	x0, #0x1                // =1
               	mov	x1, #0x2                // =2
               	add	x3, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x40
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1e               // =30
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x110]
               	ldp	x20, x21, [sp], #0x120
               	ret
               	add	x1, sp, #0xd0
               	str	xzr, [sp, #0xd0]
               	str	xzr, [sp, #0xd8]
               	str	xzr, [sp, #0xe0]
               	str	xzr, [sp, #0xe8]
               	str	xzr, [sp, #0xf0]
               	str	xzr, [sp, #0xf8]
               	str	xzr, [sp, #0x100]
               	str	xzr, [sp, #0x108]
               	str	xzr, [sp, #0x98]
               	str	xzr, [sp, #0xa0]
               	str	xzr, [sp, #0xa8]
               	str	xzr, [sp, #0xb0]
               	str	xzr, [sp, #0xc8]
               	str	x1, [sp, #0xb8]
               	mov	x0, #0x30               // =48
               	str	x0, [sp, #0xc0]
               	mov	x0, #0x14               // =20
               	str	x0, [x1]
               	add	x0, sp, #0x98
               	bl	<addr>
               	mov	x1, x0
               	add	x0, sp, #0xd0
               	add	x0, x0, #0x18
               	cmp	x1, x0
               	b.eq	<addr>
               	mov	x0, #0x29               // =41
               	ldp	x29, x30, [sp, #0x110]
               	ldp	x20, x21, [sp], #0x120
               	ret
               	mov	x0, #0x13               // =19
               	str	x0, [x1]
               	add	x0, sp, #0x98
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x2a               // =42
               	b	<addr>
               	add	x0, sp, #0xd0
               	add	x0, x0, #0x10
               	add	x1, sp, #0xd0
               	add	x1, x1, #0x10
               	cmp	x0, x1
               	b.eq	<addr>
               	mov	x0, #0x2b               // =43
               	b	<addr>
               	add	x1, sp, #0xd0
               	str	xzr, [x1]
               	add	x0, sp, #0x98
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x2d               // =45
               	b	<addr>
               	mov	x0, #-0x1               // =-1
               	add	x1, sp, #0xd0
               	str	x0, [x1]
               	add	x0, sp, #0x98
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x2e               // =46
               	b	<addr>
               	mov	x0, #0xf                // =15
               	str	x0, [sp, #0xc0]
               	mov	x0, #0x0                // =0
               	b	<addr>
               	add	x3, sp, #0x88
               	add	x0, sp, #0x60
               	str	x0, [sp, #0x88]
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x90]
               	mov	x2, #0x0                // =0
               	str	x2, [sp, #0x98]
               	str	x2, [sp, #0xa0]
               	str	x2, [sp, #0xc8]
               	add	x0, sp, #0xd0
               	str	x2, [sp, #0xd0]
               	str	x2, [sp, #0xd8]
               	str	x2, [sp, #0xe0]
               	str	x2, [sp, #0xe8]
               	str	x2, [sp, #0xf0]
               	str	x2, [sp, #0xf8]
               	str	x2, [sp, #0x100]
               	str	x2, [sp, #0x108]
               	str	x3, [sp, #0xa8]
               	str	x1, [sp, #0xb0]
               	str	x0, [sp, #0xb8]
               	mov	x1, #0x18               // =24
               	str	x1, [sp, #0xc0]
               	mov	x1, #0x100000001        // =4294967297
               	str	x1, [x0, #0x8]
               	mov	x1, #0x14               // =20
               	str	x1, [x0]
               	add	x0, x0, #0x10
               	add	x1, sp, #0x40
               	add	x1, x1, #0x4
               	ldr	w16, [x1]
               	str	w16, [x0]
               	ldrsw	x0, [sp, #0x38]
               	add	x1, sp, #0x98
               	bl	<addr>
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	b	<addr>
               	mov	x2, #0x0                // =0
               	str	x2, [sp, #0xd0]
               	str	x2, [sp, #0xd8]
               	str	x2, [sp, #0xe0]
               	str	x2, [sp, #0xe8]
               	str	x2, [sp, #0xf0]
               	str	x2, [sp, #0xf8]
               	str	x2, [sp, #0x100]
               	str	x2, [sp, #0x108]
               	mov	x0, #0x40               // =64
               	str	x0, [sp, #0xc0]
               	strb	w2, [sp, #0x60]
               	ldrsw	x0, [sp, #0x3c]
               	add	x1, sp, #0x98
               	bl	<addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x60]
               	cmp	w0, #0x72
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	b	<addr>
               	ldr	x0, [sp, #0xc0]
               	cmp	x0, #0x10
               	b.lo	<addr>
               	ldr	x0, [sp, #0xb8]
               	cbz	x0, <addr>
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0xc]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldr	x1, [x0]
               	cmp	x1, #0x14
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	b	<addr>
               	add	x1, sp, #0x50
               	add	x2, x0, #0x10
               	ldr	w16, [x2]
               	str	w16, [x1]
               	ldrsw	x0, [x0, #0x10]
               	ldrsw	x1, [sp, #0x44]
               	cmp	w0, w1
               	b.eq	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x40]
               	add	x1, sp, #0x70
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	ldrb	w0, [sp, #0x70]
               	cmp	w0, #0x78
               	b.eq	<addr>
               	mov	x0, #0x22               // =34
               	b	<addr>
               	ldrsw	x0, [sp, #0x50]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x40]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x44]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x38]
               	bl	<addr>
               	ldrsw	x0, [sp, #0x3c]
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, x21
               	add	x1, sp, #0x48
               	add	x2, sp, #0x28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x0, x21
               	mov	x1, #0x0                // =0
               	mov	x2, #0x8                // =8
               	add	x3, sp, #0x40
               	mov	x4, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	add	x0, sp, #0x78
               	mov	x2, #0x0                // =0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x1, [sp, #0x78]
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0x80]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	str	x1, [sp, #0x88]
               	mov	x1, #0x5                // =5
               	str	x1, [sp, #0x90]
               	mov	x1, #0x10               // =16
               	str	x2, [sp, #0xb8]
               	str	x2, [sp, #0xc0]
               	str	x2, [sp, #0xc8]
               	add	x3, sp, #0x48
               	str	x3, [sp, #0x98]
               	str	x1, [sp, #0xa0]
               	str	x0, [sp, #0xa8]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0xb0]
               	mov	x0, x21
               	add	x1, sp, #0x98
               	bl	<addr>
               	cmp	x0, #0x8
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	b	<addr>
               	add	x0, sp, #0x78
               	mov	x2, #0x0                // =0
               	add	x1, sp, #0x30
               	str	x1, [sp, #0x78]
               	mov	x1, #0x4                // =4
               	str	x1, [sp, #0x80]
               	add	x1, sp, #0x38
               	str	x1, [sp, #0x88]
               	mov	x1, #0x8                // =8
               	str	x1, [sp, #0x90]
               	mov	x1, #0x10               // =16
               	str	x2, [sp, #0xc8]
               	add	x3, sp, #0x58
               	str	xzr, [sp, #0x58]
               	str	xzr, [sp, #0x60]
               	str	x3, [sp, #0x98]
               	str	x1, [sp, #0xa0]
               	str	x0, [sp, #0xa8]
               	mov	x0, #0x2                // =2
               	str	x0, [sp, #0xb0]
               	add	x0, sp, #0xd0
               	str	x0, [sp, #0xb8]
               	mov	x0, #0x40               // =64
               	str	x0, [sp, #0xc0]
               	mov	x0, x21
               	add	x1, sp, #0x98
               	bl	<addr>
               	cmp	x0, #0x8
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	b	<addr>
               	add	x0, sp, #0x30
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x38
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xf                // =15
               	b	<addr>
               	ldr	w0, [sp, #0xa0]
               	cmp	w0, #0x10
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x5a]
               	ldrh	w1, [sp, #0x4a]
               	cmp	w0, w1
               	b.ne	<addr>
               	ldr	w20, [sp, #0x5c]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7f00, lsl #16
               	bl	<addr>
               	mov	w0, w0
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	b	<addr>
               	ldrsw	x0, [sp, #0xc8]
               	mov	x17, #0x28              // =40
               	and	x0, x0, x17
               	cbz	x0, <addr>
               	mov	x0, #0x11               // =17
               	b	<addr>
               	ldr	x0, [sp, #0xc0]
               	cmp	x0, #0x10
               	b.lo	<addr>
               	ldr	x1, [sp, #0xb8]
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x0, sp, #0x98
               	bl	<addr>
               	mov	x1, x0
               	cbz	x1, <addr>
               	ldrsw	x0, [x1, #0x8]
               	cbnz	w0, <addr>
               	ldrsw	x0, [x1, #0xc]
               	cmp	w0, #0x8
               	b.ne	<addr>
               	ldr	x0, [x1]
               	cmp	x0, #0x1c
               	b.ne	<addr>
               	add	x0, sp, #0x68
               	add	x2, x1, #0x10
               	ldr	x16, [x2]
               	str	x16, [x0]
               	ldr	w16, [x2, #0x8]
               	str	w16, [x0, #0x8]
               	ldr	w20, [x1, #0x18]
               	str	x1, [sp, #0x18]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x7f00, lsl #16
               	bl	<addr>
               	mov	w0, w0
               	ldr	x1, [sp, #0x18]
               	cmp	x20, x0
               	mov	x20, #0x0               // =0
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x68]
               	cmp	w0, #0x0
               	cset	x20, gt
               	b	<addr>
               	mov	x0, #0x12               // =18
               	b	<addr>
               	mov	x0, x21
               	bl	<addr>
               	cmp	x20, #0x0
               	mov	x17, #0x13              // =19
               	csel	x0, xzr, x17, ne
               	b	<addr>
               	mov	x1, #0x0                // =0
               	b	<addr>
