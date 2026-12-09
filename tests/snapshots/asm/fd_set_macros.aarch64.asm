
fd_set_macros.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	mov	x1, sp
               	mov	x2, #0x80               // =128
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x3, x1, x0
               	str	q0, [x3]
               	add	x0, x0, #0x10
               	cmp	x0, x2
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cbnz	w2, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x80
               	b.lt	<addr>
               	mov	x2, sp
               	ldrb	w0, [sp]
               	orr	x0, x0, #0x1
               	orr	x0, x0, #0x80
               	strb	w0, [sp]
               	ldrb	w1, [sp, #0x1]
               	orr	x1, x1, #0x1
               	strb	w1, [sp, #0x1]
               	ldrb	w1, [sp, #0xc]
               	orr	x1, x1, #0x10
               	strb	w1, [sp, #0xc]
               	tbnz	w0, #0x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp]
               	tbz	w0, #0x1, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x6]
               	tbz	w1, #0x2, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	w0, #0x81
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w1, [sp, #0x1]
               	cmp	w1, #0x1
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w3, [sp, #0xc]
               	cmp	w3, #0x10
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	and	x0, x0, #0xffffffffffffff7f
               	strb	w0, [sp]
               	tbz	w0, #0x7, <addr>
               	mov	x0, #0x15               // =21
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	tbnz	w0, #0x0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	tbnz	w1, #0x0, <addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	orr	x0, x0, #0x1
               	strb	w0, [sp]
               	mov	x1, #0x80               // =128
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x3, x2, x0
               	str	q0, [x3]
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	ldrb	w0, [sp]
               	tbz	w0, #0x0, <addr>
               	mov	x0, #0x19               // =25
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrb	w0, [sp, #0xc]
               	tbz	w0, #0x4, <addr>
               	mov	x0, #0x1a               // =26
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
