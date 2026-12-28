
duff_switch_into_loop.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #0x20               // =32
               	add	x2, sp, #0x10
               	add	x3, sp, #0x38
               	mov	x1, #0x0                // =0
               	mov	x16, #0x100             // =256
               	movk	x16, #0x302, lsl #16
               	movk	x16, #0x504, lsl #32
               	movk	x16, #0x706, lsl #48
               	dup	v0.2d, x16
               	mov	x16, #0x908             // =2312
               	movk	x16, #0xb0a, lsl #16
               	movk	x16, #0xd0c, lsl #32
               	movk	x16, #0xf0e, lsl #48
               	fmov	d1, x16
               	mov	v0.d[1], v1.d[0]
               	movi	v1.16b, #0x10
               	movi	v2.2d, #0000000000000000
               	str	q0, [x2, x1]
               	str	q2, [x3, x1]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, #0x20
               	b.ne	<addr>
               	cmp	w0, #0x27
               	b.ge	<addr>
               	add	x1, sp, #0x10
               	strb	w0, [x1, x0]
               	add	x1, sp, #0x38
               	strb	wzr, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x27
               	b.lt	<addr>
               	add	x20, sp, #0x38
               	add	x21, sp, #0x10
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
