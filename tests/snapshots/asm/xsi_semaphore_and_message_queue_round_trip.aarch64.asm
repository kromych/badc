
xsi_semaphore_and_message_queue_round_trip.aarch64:	file format elf64-littleaarch64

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

<messages>:
               	str	x20, [sp, #-0xc0]!
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	mov	x0, #0x0                // =0
               	mov	x1, #0x380              // =896
               	bl	<addr>
               	mov	x20, x0
               	tbz	w20, #0x1f, <addr>
               	mov	x0, #0x1e               // =30
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	add	x0, sp, #0x20
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x20]
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	add	x1, sp, #0x20
               	mov	x2, #0x6                // =6
               	mov	x3, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1f               // =31
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	add	x0, sp, #0x20
               	mov	x1, #0x2                // =2
               	str	x1, [sp, #0x20]
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x0, x20
               	add	x1, sp, #0x20
               	mov	x2, #0xf                // =15
               	mov	x3, #0x800              // =2048
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x20               // =32
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, x20
               	mov	x1, #0x2                // =2
               	add	x2, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x21               // =33
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	ldr	x0, [sp, #0x88]
               	cmp	x0, #0x2
               	b.ne	<addr>
               	ldrsw	x17, [sp, #0x98]
               	str	x17, [sp, #0x18]
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x16, [sp, #0x18]
               	cmp	x16, x0
               	b.ne	<addr>
               	ldr	w0, [sp, #0x4c]
               	and	x0, x0, #0x1ff
               	cmp	w0, #0x180
               	b.eq	<addr>
               	mov	x0, #0x22               // =34
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x4, #0x0                // =0
               	stp	x4, x4, [sp, #0x20]
               	str	x4, [sp, #0x30]
               	mov	x0, x20
               	add	x1, sp, #0x20
               	mov	x2, #0x10               // =16
               	mov	x3, #0x2                // =2
               	bl	<addr>
               	cmp	x0, #0xf
               	b.ne	<addr>
               	add	x0, sp, #0x20
               	ldr	x1, [sp, #0x20]
               	cmp	x1, #0x2
               	b.ne	<addr>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x23               // =35
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, x20
               	add	x1, sp, #0x20
               	mov	x2, #0x3                // =3
               	mov	x3, #0x0                // =0
               	mov	x4, #0x800              // =2048
               	bl	<addr>
               	cmn	x0, #0x1
               	b.ne	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x24               // =36
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x3, #0x0                // =0
               	stp	x3, x3, [sp, #0x20]
               	str	x3, [sp, #0x30]
               	mov	x0, x20
               	add	x1, sp, #0x20
               	mov	x2, #0x3                // =3
               	mov	x4, #0x1000             // =4096
               	bl	<addr>
               	cmp	x0, #0x3
               	b.ne	<addr>
               	add	x0, sp, #0x20
               	ldr	x1, [sp, #0x20]
               	cmp	x1, #0x1
               	b.ne	<addr>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x25               // =37
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, x20
               	add	x1, sp, #0x20
               	mov	x2, #0x10               // =16
               	mov	x3, #0x0                // =0
               	mov	x4, #0x800              // =2048
               	bl	<addr>
               	cmn	x0, #0x1
               	b.ne	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0x2a
               	b.eq	<addr>
               	mov	x0, #0x26               // =38
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, x20
               	mov	x1, #0x2                // =2
               	add	x2, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	x0, [sp, #0x88]
               	cbnz	x0, <addr>
               	ldrsw	x17, [sp, #0x9c]
               	str	x17, [sp, #0x18]
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x16, [sp, #0x18]
               	cmp	x16, x0
               	b.eq	<addr>
               	mov	x0, #0x27               // =39
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x28               // =40
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret

<main>:
               	str	x20, [sp, #-0xa0]!
               	stp	x29, x30, [sp, #0x90]
               	add	x29, sp, #0x90
               	add	x0, sp, #0x20
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x2                // =2
               	mov	x2, #0x380              // =896
               	bl	<addr>
               	mov	x20, x0
               	tbz	w20, #0x1f, <addr>
               	mov	x0, #0xa                // =10
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
               	bl	<addr>
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x11               // =17
               	add	x3, sp, #0x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	add	x0, sp, #0x20
               	and	x0, x0, #0xffffffff00000000
               	orr	x3, x0, #0x7
               	mov	x0, x20
               	mov	x1, #0x1                // =1
               	mov	x2, #0x10               // =16
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x3
               	b.ne	<addr>
               	mov	x0, x20
               	mov	x1, #0x1                // =1
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	b	<addr>
               	mov	x0, #0xfffe0000         // =4294836224
               	movk	x0, #0x1, lsl #48
               	str	x0, [sp, #0x28]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x1000, lsl #16
               	str	w0, [sp, #0x30]
               	mov	x0, x20
               	add	x1, sp, #0x28
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xe                // =14
               	b	<addr>
               	mov	x0, #-0x2               // =-2
               	strh	w0, [sp, #0x2a]
               	mov	x0, #0x800              // =2048
               	strh	w0, [sp, #0x2c]
               	mov	x0, x20
               	add	x1, sp, #0x28
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cmn	x0, #0x1
               	b.ne	<addr>
               	bl	<addr>
               	ldrsw	x0, [x0]
               	cmp	w0, #0xb
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	b	<addr>
               	mov	x0, #0xffffffff         // =4294967295
               	str	w0, [sp, #0x20]
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0xd                // =13
               	add	x3, sp, #0x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrh	w0, [sp, #0x20]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x22]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	b	<addr>
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0xb                // =11
               	bl	<addr>
               	sxtw	x0, w0
               	str	x0, [sp, #0x18]
               	bl	<addr>
               	sxtw	x0, w0
               	ldr	x16, [sp, #0x18]
               	cmp	x16, x0
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	b	<addr>
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x2                // =2
               	add	x3, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x12               // =18
               	b	<addr>
               	ldr	x0, [sp, #0x78]
               	cmp	x0, #0x2
               	b.ne	<addr>
               	ldr	w0, [sp, #0x4c]
               	and	x0, x0, #0x1ff
               	cmp	w0, #0x180
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	b	<addr>
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x14               // =20
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
