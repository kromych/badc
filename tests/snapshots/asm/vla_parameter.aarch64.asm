
vla_parameter.aarch64:	file format elf64-littleaarch64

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

<rows>:
               	sxtw	x0, w0
               	add	x2, x1, x0
               	sub	x1, x2, x1
               	cmp	x1, x0
               	cset	x0, eq
               	ret

<sum>:
               	sxtw	x0, w0
               	lsl	x10, x0, #2
               	mov	x7, #0x0                // =0
               	and	x4, x0, #0xfffffffffffffffc
               	lsl	x8, x4, #2
               	movi	v1.2d, #0000000000000000
               	mov	x3, x7
               	mov	x2, #0x0                // =0
               	madd	x6, x7, x10, x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	madd	x5, x7, x10, x1
               	mov	x2, #0x0                // =0
               	mov	v0.16b, v1.16b
               	ldr	q2, [x5, x2]
               	add	v0.4s, v0.4s, v2.4s
               	add	x2, x2, #0x10
               	cmp	x2, x8
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x2, v0.s[0]
               	add	x2, x3, x2
               	mov	x3, x2
               	mov	x2, x4
               	cmp	w2, w0
               	b.ge	<addr>
               	ldrsw	x5, [x6, x2, lsl #2]
               	add	x3, x3, x5
               	add	x2, x2, #0x1
               	cmp	w2, w0
               	b.lt	<addr>
               	add	x7, x7, #0x1
               	cmp	w7, #0x2
               	b.lt	<addr>
               	sxtw	x0, w10
               	add	x0, x0, x0, lsr #62
               	asr	x0, x0, #2
               	mov	x17, #0x3e8             // =1000
               	mul	x0, x0, x17
               	add	x0, x3, x0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	add	x1, x0, #0x5
               	sub	x2, x1, x0
               	cmp	x2, #0x5
               	cset	x2, eq
               	cmp	w2, #0x0
               	cset	x2, eq
               	add	x0, x0, #0xa
               	sub	x0, x0, x1
               	cmp	x0, #0x5
               	cset	x0, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	orr	x0, x2, x0, lsl #1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
