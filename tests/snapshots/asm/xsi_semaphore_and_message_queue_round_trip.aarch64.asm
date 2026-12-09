
xsi_semaphore_and_message_queue_round_trip.aarch64:	file format elf64-littleaarch64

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

<semaphores>:
               	str	x20, [sp, #-0xb0]!
               	stp	x29, x30, [sp, #0xa0]
               	add	x29, sp, #0xa0
               	add	x0, sp, #0x28
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	w16, [x1]
               	str	w16, [x0]
               	mov	x0, #0x0                // =0
               	mov	x1, #0x2                // =2
               	mov	x2, #0x380              // =896
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x0
               	b.ge	<addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	add	x3, sp, #0x30
               	add	x0, sp, #0x28
               	str	x0, [sp, #0x30]
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x11               // =17
               	ldr	x3, [x3]
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	add	x3, sp, #0x30
               	mov	x0, #0x7                // =7
               	str	w0, [sp, #0x30]
               	mov	x0, x20
               	mov	x1, #0x1                // =1
               	mov	x2, #0x10               // =16
               	ldr	x3, [x3]
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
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
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	mov	x0, #0xfffe0000         // =4294836224
               	movk	x0, #0x1, lsl #48
               	str	x0, [sp, #0x38]
               	mov	x0, #0x1                // =1
               	movk	x0, #0x1000, lsl #16
               	str	w0, [sp, #0x40]
               	mov	x0, x20
               	add	x1, sp, #0x38
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xe                // =14
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	mov	x0, #-0x2               // =-2
               	strh	w0, [sp, #0x3a]
               	mov	x0, #0x800              // =2048
               	strh	w0, [sp, #0x3c]
               	mov	x0, x20
               	add	x1, sp, #0x38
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
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	add	x0, sp, #0x28
               	mov	x1, #0xffffffff         // =4294967295
               	str	w1, [sp, #0x28]
               	add	x3, sp, #0x30
               	str	x0, [sp, #0x30]
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0xd                // =13
               	ldr	x3, [x3]
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrh	w0, [sp, #0x28]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x2a]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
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
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	add	x3, sp, #0x30
               	add	x0, sp, #0x48
               	str	x0, [sp, #0x30]
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x2                // =2
               	ldr	x3, [x3]
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x12               // =18
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	ldr	x0, [sp, #0x88]
               	cmp	x0, #0x2
               	b.ne	<addr>
               	ldr	w0, [sp, #0x5c]
               	and	x0, x0, #0x1ff
               	cmp	w0, #0x180
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x14               // =20
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret

<main>:
               	str	x20, [sp, #-0xc0]!
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x20, [sp], #0xc0
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x380              // =896
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x0
               	b.ge	<addr>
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
               	b	<addr>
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
               	b	<addr>
               	mov	x0, x20
               	mov	x1, #0x2                // =2
               	add	x2, sp, #0x38
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x21               // =33
               	b	<addr>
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
               	b	<addr>
               	mov	x4, #0x0                // =0
               	str	x4, [sp, #0x20]
               	str	x4, [sp, #0x28]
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
               	b	<addr>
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
               	b	<addr>
               	mov	x3, #0x0                // =0
               	str	x3, [sp, #0x20]
               	str	x3, [sp, #0x28]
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
               	b	<addr>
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
               	b	<addr>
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
               	b	<addr>
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x28               // =40
               	b	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
