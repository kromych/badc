
duff_switch_into_loop.aarch64:	file format elf64-littleaarch64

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

<send>:
               	sxtw	x2, w2
               	add	x3, x2, #0x7
               	sxtw	x3, w3
               	add	x3, x3, x3, lsr #61
               	asr	x3, x3, #3
               	lsr	x4, x2, #61
               	add	x2, x2, x4
               	and	x2, x2, #0x7
               	sub	x2, x2, x4
               	cmp	x2, #0x8
               	b.hs	<addr>
               	adrp	x17, <page>
               	add	x17, x17, <lo12>
               	ldr	x17, [x17, x2, lsl #3]
               	br	x17
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	add	x0, x0, #0x1
               	ldrb	w2, [x1], #0x1
               	sturb	w2, [x0, #-0x1]
               	sub	x3, x3, #0x1
               	cmp	w3, #0x0
               	b.gt	<addr>
               	mov	x0, #0x0                // =0
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x70]!
               	stp	x29, x30, [sp, #0x60]
               	add	x29, sp, #0x60
               	mov	x2, #0x0                // =0
               	mov	x0, #0x27               // =39
               	sub	x3, x29, #0x50
               	sub	x4, x29, #0x28
               	cmp	x0, #0x20
               	b.lt	<addr>
               	and	x0, x0, #0xfffffffffffffff0
               	sub	x5, x29, #0x50
               	sub	x6, x29, #0x28
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x7, #0x1                // =1
               	mov	v0.b[1], w7
               	mov	x7, #0x2                // =2
               	mov	v0.b[2], w7
               	mov	x7, #0x3                // =3
               	mov	v0.b[3], w7
               	mov	x7, #0x4                // =4
               	mov	v0.b[4], w7
               	mov	x7, #0x5                // =5
               	mov	v0.b[5], w7
               	mov	x7, #0x6                // =6
               	mov	v0.b[6], w7
               	mov	x7, #0x7                // =7
               	mov	v0.b[7], w7
               	mov	x7, #0x8                // =8
               	mov	v0.b[8], w7
               	mov	x7, #0x9                // =9
               	mov	v0.b[9], w7
               	mov	x7, #0xa                // =10
               	mov	v0.b[10], w7
               	mov	x7, #0xb                // =11
               	mov	v0.b[11], w7
               	mov	x7, #0xc                // =12
               	mov	v0.b[12], w7
               	mov	x7, #0xd                // =13
               	mov	v0.b[13], w7
               	mov	x7, #0xe                // =14
               	mov	v0.b[14], w7
               	mov	x7, #0xf                // =15
               	mov	v0.b[15], w7
               	movi	v1.16b, #0x10
               	movi	v2.2d, #0000000000000000
               	add	x7, x5, x1
               	str	q0, [x7]
               	add	x7, x6, x1
               	str	q2, [x7]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, x0
               	b.ne	<addr>
               	cmp	w0, #0x27
               	b.ge	<addr>
               	strb	w0, [x3, x0]
               	strb	w2, [x4, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x27
               	b.lt	<addr>
               	sub	x20, x29, #0x28
               	sub	x21, x29, #0x50
               	mov	x0, x20
               	mov	x1, x21
               	mov	x2, #0x27               // =39
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x20, x0]
               	ldrb	w2, [x21, x0]
               	cmp	w1, w2
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x27
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x60]
               	ldp	x20, x21, [sp], #0x70
               	ret
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x60]
               	ldp	x20, x21, [sp], #0x70
               	ret
               	mov	x0, x2
               	b	<addr>
