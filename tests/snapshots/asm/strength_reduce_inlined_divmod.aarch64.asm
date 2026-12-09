
strength_reduce_inlined_divmod.aarch64:	file format elf64-littleaarch64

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

<ints>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	w2, [sp, #0x8]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x3, x1, x4
               	asr	x3, x3, #34
               	add	x3, x3, x3, lsr #63
               	ldrsw	x6, [sp, #0x8]
               	sdiv	w6, w1, w6
               	cmp	w3, w6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsw	x6, [sp, #0x8]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x7                // =7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	w2, [sp, #0x10]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x3, x1, x4
               	asr	x3, x3, #34
               	add	x3, x3, x3, lsr #63
               	ldrsw	x6, [sp, #0x10]
               	sdiv	w6, w1, w6
               	cmp	w3, w6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsw	x6, [sp, #0x10]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7               // =-7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	w2, [sp, #0x18]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x3, x1, x4
               	asr	x3, x3, #34
               	add	x3, x3, x3, lsr #63
               	neg	x3, x3
               	ldrsw	x6, [sp, #0x18]
               	sdiv	w6, w1, w6
               	cmp	w3, w6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsw	x6, [sp, #0x18]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x20]
               	ldr	x1, [x2, x0, lsl #3]
               	ldrsw	x3, [sp, #0x20]
               	sdiv	w3, w1, w3
               	cmp	w1, w3
               	b.ne	<addr>
               	ldrsw	x3, [sp, #0x20]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x80000000        // =-2147483648
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #-0x1               // =-1
               	str	w1, [sp, #0x28]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	w1, w2
               	b.eq	<addr>
               	neg	x4, x1
               	ldrsw	x5, [sp, #0x28]
               	sdiv	w5, w1, w5
               	cmp	w4, w5
               	b.ne	<addr>
               	ldrsw	x4, [sp, #0x28]
               	sdiv	w17, w1, w4
               	msub	w1, w17, w4, w1
               	cbz	w1, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x2                // =2
               	str	w1, [sp, #0x30]
               	ldr	x1, [x3, x0, lsl #3]
               	sxtw	x1, w1
               	add	x2, x1, x1, lsr #63
               	asr	x2, x2, #1
               	ldrsw	x4, [sp, #0x30]
               	sdiv	w4, w1, w4
               	cmp	w2, w4
               	b.ne	<addr>
               	sub	x2, x1, x2, lsl #1
               	ldrsw	x4, [sp, #0x30]
               	sdiv	w17, w1, w4
               	msub	w1, w17, w4, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x2               // =-2
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0x38]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	add	x3, x1, x1, lsr #63
               	asr	x3, x3, #1
               	neg	x3, x3
               	ldrsw	x5, [sp, #0x38]
               	sdiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsw	x5, [sp, #0x38]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0x400              // =1024
               	str	w1, [sp, #0x40]
               	ldr	x1, [x3, x0, lsl #3]
               	sxtw	x1, w1
               	add	x2, x1, x1, lsr #54
               	asr	x2, x2, #10
               	ldrsw	x4, [sp, #0x40]
               	sdiv	w4, w1, w4
               	cmp	w2, w4
               	b.ne	<addr>
               	sub	x2, x1, x2, lsl #10
               	ldrsw	x4, [sp, #0x40]
               	sdiv	w17, w1, w4
               	msub	w1, w17, w4, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x7fffffff         // =2147483647
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0x48]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	add	x3, x1, x1, lsl #30
               	asr	x3, x3, #61
               	add	x3, x3, x3, lsr #63
               	ldrsw	x5, [sp, #0x48]
               	sdiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsw	x5, [sp, #0x48]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x80000000        // =-2147483648
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0x50]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	add	x3, x1, x1, lsr #33
               	asr	x3, x3, #31
               	neg	x3, x3
               	ldrsw	x5, [sp, #0x50]
               	sdiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsw	x5, [sp, #0x50]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7fffffff        // =-2147483647
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0x58]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	add	x3, x1, x1, lsl #30
               	asr	x3, x3, #61
               	add	x3, x3, x3, lsr #63
               	neg	x3, x3
               	ldrsw	x5, [sp, #0x58]
               	sdiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsw	x5, [sp, #0x58]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x5, #0x6667             // =26215
               	movk	x5, #0x6666, lsl #16
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	str	w2, [sp, #0x60]
               	ldr	x1, [x6, x0, lsl #3]
               	mov	w3, w1
               	lsr	x4, x3, #1
               	mul	x4, x4, x5
               	lsr	x4, x4, #33
               	ldr	w7, [sp, #0x60]
               	udiv	w7, w1, w7
               	cmp	w4, w7
               	b.ne	<addr>
               	msub	x3, x4, x2, x3
               	ldr	w4, [sp, #0x60]
               	udiv	w17, w1, w4
               	msub	w1, w17, w4, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x5, #0x4925             // =18725
               	movk	x5, #0x2492, lsl #16
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	str	w3, [sp, #0x68]
               	ldr	x1, [x6, x0, lsl #3]
               	mov	w2, w1
               	mul	x4, x2, x5
               	lsr	x4, x4, #32
               	sub	x7, x2, x4
               	add	x4, x4, x7, lsr #1
               	lsr	x4, x4, #2
               	ldr	w7, [sp, #0x68]
               	udiv	w7, w1, w7
               	cmp	w4, w7
               	b.ne	<addr>
               	msub	x2, x4, x3, x2
               	ldr	w4, [sp, #0x68]
               	udiv	w17, w1, w4
               	msub	w1, w17, w4, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x70]
               	ldr	x1, [x2, x0, lsl #3]
               	ldr	w3, [sp, #0x70]
               	udiv	w3, w1, w3
               	cmp	w1, w3
               	b.ne	<addr>
               	ldr	w3, [sp, #0x70]
               	udiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x40               // =64
               	str	w1, [sp, #0x78]
               	ldr	x1, [x4, x0, lsl #3]
               	mov	w2, w1
               	lsr	x3, x2, #6
               	ldr	w5, [sp, #0x78]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	sub	x2, x2, x3, lsl #6
               	ldr	w3, [sp, #0x78]
               	udiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x80000000         // =2147483648
               	str	w1, [sp, #0x80]
               	ldr	x1, [x4, x0, lsl #3]
               	mov	w2, w1
               	lsr	x3, x2, #31
               	ldr	w5, [sp, #0x80]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	sub	x2, x2, x3, lsl #31
               	ldr	w3, [sp, #0x80]
               	udiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x1                // =1
               	movk	x2, #0x8000, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0x88]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0x88]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	w5, [sp, #0x88]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xfffffffe         // =4294967294
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0x90]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0x90]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	w5, [sp, #0x90]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xffffffff         // =4294967295
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0x98]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0x98]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	w5, [sp, #0x98]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xfffd             // =65533
               	movk	x2, #0xffff, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x3               // =-3
               	str	w1, [sp, #0xa0]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0xa0]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	w5, [sp, #0xa0]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xffffffff         // =4294967295
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x1               // =-1
               	str	w1, [sp, #0xa8]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0xa8]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	w5, [sp, #0xa8]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret

<wides>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	mov	x6, #0x6667             // =26215
               	movk	x6, #0x6666, lsl #16
               	movk	x6, #0x6666, lsl #32
               	movk	x6, #0x6666, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x3, x1, x6
               	asr	x3, x3, #2
               	add	x3, x3, x3, lsr #63
               	ldr	x7, [sp]
               	sdiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x3e8             // =-1000
               	mov	x6, #0xf7cf             // =63439
               	movk	x6, #0xe353, lsl #16
               	movk	x6, #0x9ba5, lsl #32
               	movk	x6, #0x20c4, lsl #48
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x8]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x3, x1, x6
               	asr	x3, x3, #7
               	add	x3, x3, x3, lsr #63
               	neg	x3, x3
               	ldr	x7, [sp, #0x8]
               	sdiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0x8]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x5555555555555555 // =6148914691236517205
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x10]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	x1, x2
               	b.eq	<addr>
               	ldr	x4, [sp, #0x10]
               	sdiv	x4, x1, x4
               	cmp	x1, x4
               	b.ne	<addr>
               	ldr	x4, [sp, #0x10]
               	sdiv	x17, x1, x4
               	msub	x1, x17, x4, x1
               	cbz	x1, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x8000000000000000 // =-9223372036854775808
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #-0x1               // =-1
               	str	x1, [sp, #0x18]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	x1, x2
               	b.eq	<addr>
               	neg	x4, x1
               	ldr	x5, [sp, #0x18]
               	sdiv	x5, x1, x5
               	cmp	x4, x5
               	b.ne	<addr>
               	ldr	x4, [sp, #0x18]
               	sdiv	x17, x1, x4
               	msub	x1, x17, x4, x1
               	cbz	x1, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x5555555555555555 // =6148914691236517205
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #0x1000             // =4096
               	str	x1, [sp, #0x20]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	x1, x3
               	b.eq	<addr>
               	asr	x2, x1, #63
               	add	x2, x1, x2, lsr #52
               	asr	x2, x2, #12
               	ldr	x5, [sp, #0x20]
               	sdiv	x5, x1, x5
               	cmp	x2, x5
               	b.ne	<addr>
               	sub	x2, x1, x2, lsl #12
               	ldr	x5, [sp, #0x20]
               	sdiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	x2, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x100000001        // =4294967297
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	mov	x6, #-0xffff            // =-65535
               	movk	x6, #0x8000, lsl #16
               	movk	x6, #0x7fff, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x28]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x3, x1, x6
               	asr	x3, x3, #31
               	add	x3, x3, x3, lsr #63
               	ldr	x7, [sp, #0x28]
               	sdiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0x28]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x6, #0x1                // =1
               	movk	x6, #0x4000, lsl #48
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	mov	x2, #0x7fffffffffffffff // =9223372036854775807
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x30]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x3, x1, x6
               	asr	x3, x3, #61
               	add	x3, x3, x3, lsr #63
               	ldr	x7, [sp, #0x30]
               	sdiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0x30]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x1, #0x0                // =0
               	mov	x2, #-0x8000000000000000 // =-9223372036854775808
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x38]
               	ldr	x0, [x5, x1, lsl #3]
               	cmp	x0, x4
               	b.eq	<addr>
               	asr	x3, x0, #63
               	add	x3, x0, x3, lsr #1
               	asr	x3, x3, #63
               	neg	x3, x3
               	ldr	x6, [sp, #0x38]
               	sdiv	x6, x0, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x0
               	ldr	x6, [sp, #0x38]
               	sdiv	x17, x0, x6
               	msub	x0, x17, x6, x0
               	cmp	x3, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	mov	x5, #0x6667             // =26215
               	movk	x5, #0x6666, lsl #16
               	movk	x5, #0x6666, lsl #32
               	movk	x5, #0x6666, lsl #48
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x40]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	lsr	x3, x1, #1
               	umulh	x3, x3, x5
               	lsr	x3, x3, #1
               	ldr	x7, [sp, #0x40]
               	udiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0x40]
               	udiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x1, #0x0                // =0
               	mov	x2, #0x7                // =7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	movk	x4, #0x4924, lsl #32
               	movk	x4, #0x2492, lsl #48
               	mov	x5, #0x5555555555555555 // =6148914691236517205
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x48]
               	ldr	x0, [x6, x1, lsl #3]
               	cmp	x0, x5
               	b.eq	<addr>
               	umulh	x3, x0, x4
               	sub	x7, x0, x3
               	add	x3, x3, x7, lsr #1
               	lsr	x3, x3, #2
               	ldr	x7, [sp, #0x48]
               	udiv	x7, x0, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x0
               	ldr	x7, [sp, #0x48]
               	udiv	x17, x0, x7
               	msub	x0, x17, x7, x0
               	cmp	x3, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x5555555555555555 // =6148914691236517205
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #0x100000000        // =4294967296
               	str	x1, [sp, #0x50]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	x1, x3
               	b.eq	<addr>
               	lsr	x2, x1, #32
               	ldr	x5, [sp, #0x50]
               	udiv	x5, x1, x5
               	cmp	x2, x5
               	b.ne	<addr>
               	sub	x2, x1, x2, lsl #32
               	ldr	x5, [sp, #0x50]
               	udiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	x2, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x8000000000000000 // =-9223372036854775808
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x58]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	lsr	x3, x1, #63
               	ldr	x6, [sp, #0x58]
               	udiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x58]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7fffffffffffffff // =-9223372036854775807
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x60]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	cmp	x1, x2
               	cset	x3, hs
               	ldr	x6, [sp, #0x60]
               	udiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x60]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x5555555555555555 // =6148914691236517205
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #-0x1               // =-1
               	str	x1, [sp, #0x68]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	x1, x3
               	b.eq	<addr>
               	cmn	x1, #0x1
               	cset	x2, hs
               	ldr	x5, [sp, #0x68]
               	udiv	x5, x1, x5
               	cmp	x2, x5
               	b.ne	<addr>
               	add	x2, x1, x2
               	ldr	x5, [sp, #0x68]
               	udiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	x2, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x3               // =-3
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x70]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	cmn	x1, #0x3
               	cset	x3, hs
               	ldr	x6, [sp, #0x70]
               	udiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x70]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	mov	x5, #0x6667             // =26215
               	movk	x5, #0x6666, lsl #16
               	movk	x5, #0x6666, lsl #32
               	movk	x5, #0x6666, lsl #48
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x78]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x3, x1, x5
               	asr	x3, x3, #2
               	add	x3, x3, x3, lsr #63
               	ldr	x7, [sp, #0x78]
               	sdiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0x78]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7               // =-7
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	movk	x4, #0x9249, lsl #32
               	movk	x4, #0x4924, lsl #48
               	mov	x5, #0x5555555555555555 // =6148914691236517205
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x80]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x5
               	b.eq	<addr>
               	smulh	x3, x1, x4
               	asr	x3, x3, #1
               	add	x3, x3, x3, lsr #63
               	neg	x3, x3
               	ldr	x7, [sp, #0x80]
               	sdiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0x80]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x1, #0x0                // =0
               	mov	x3, #0x5555555555555555 // =6148914691236517205
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.ge	<addr>
               	mov	x0, #0x40000000         // =1073741824
               	str	x0, [sp, #0x88]
               	ldr	x0, [x4, x1, lsl #3]
               	cmp	x0, x3
               	b.eq	<addr>
               	asr	x2, x0, #63
               	add	x2, x0, x2, lsr #34
               	asr	x2, x2, #30
               	ldr	x5, [sp, #0x88]
               	sdiv	x5, x0, x5
               	cmp	x2, x5
               	b.ne	<addr>
               	sub	x2, x0, x2, lsl #30
               	ldr	x5, [sp, #0x88]
               	sdiv	x17, x0, x5
               	msub	x0, x17, x5, x0
               	cmp	x2, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x8000000000000000 // =-9223372036854775808
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #-0x1               // =-1
               	str	x1, [sp, #0x90]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	x1, x2
               	b.eq	<addr>
               	neg	x4, x1
               	ldr	x5, [sp, #0x90]
               	sdiv	x5, x1, x5
               	cmp	x4, x5
               	b.ne	<addr>
               	ldr	x4, [sp, #0x90]
               	sdiv	x17, x1, x4
               	msub	x1, x17, x4, x1
               	cbz	x1, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	mov	x5, #0x6667             // =26215
               	movk	x5, #0x6666, lsl #16
               	movk	x5, #0x6666, lsl #32
               	movk	x5, #0x6666, lsl #48
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0x98]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	lsr	x3, x1, #1
               	umulh	x3, x3, x5
               	lsr	x3, x3, #1
               	ldr	x7, [sp, #0x98]
               	udiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0x98]
               	udiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x1                // =1
               	movk	x2, #0x8000, lsl #16
               	mov	x4, #-0xffff            // =-65535
               	movk	x4, #0x8000, lsl #16
               	movk	x4, #0x3fff, lsl #48
               	mov	x5, #0x5555555555555555 // =6148914691236517205
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0xa0]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x5
               	b.eq	<addr>
               	umulh	x3, x1, x4
               	lsr	x3, x3, #29
               	ldr	x7, [sp, #0xa0]
               	udiv	x7, x1, x7
               	cmp	x3, x7
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x7, [sp, #0xa0]
               	udiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x3               // =-3
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	str	x2, [sp, #0xa8]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	cmn	x1, #0x3
               	cset	x3, hs
               	ldr	x6, [sp, #0xa8]
               	udiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0xa8]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x3, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xb0
               	ldp	x29, x30, [sp], #0x10
               	ret

<converted>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x90
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	strb	w2, [sp, #0x8]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtb	x1, w1
               	mul	x3, x1, x4
               	asr	x3, x3, #32
               	add	x3, x3, x3, lsr #63
               	ldrsb	x6, [sp, #0x8]
               	sdiv	w6, w1, w6
               	cmp	w3, w6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsb	x6, [sp, #0x8]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x80              // =-128
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	strb	w2, [sp, #0x10]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtb	x1, w1
               	add	x3, x1, x1, lsr #57
               	asr	x3, x3, #7
               	neg	x3, x3
               	ldrsb	x5, [sp, #0x10]
               	sdiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsb	x5, [sp, #0x10]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #-0x1               // =-1
               	strb	w1, [sp, #0x18]
               	ldr	x1, [x2, x0, lsl #3]
               	sxtb	x1, w1
               	neg	x3, x1
               	ldrsb	x4, [sp, #0x18]
               	sdiv	w4, w1, w4
               	cmp	w3, w4
               	b.ne	<addr>
               	ldrsb	x3, [sp, #0x18]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	strb	w2, [sp, #0x20]
               	ldr	x1, [x5, x0, lsl #3]
               	and	x1, x1, #0xff
               	mul	x3, x1, x4
               	lsr	x3, x3, #32
               	ldrb	w6, [sp, #0x20]
               	sdiv	w6, w1, w6
               	cmp	w3, w6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrb	w6, [sp, #0x20]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xff               // =255
               	mov	x4, #0x102              // =258
               	movk	x4, #0x101, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	strb	w2, [sp, #0x28]
               	ldr	x1, [x5, x0, lsl #3]
               	and	x1, x1, #0xff
               	mul	x3, x1, x4
               	lsr	x3, x3, #32
               	ldrb	w6, [sp, #0x28]
               	sdiv	w6, w1, w6
               	cmp	w3, w6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrb	w6, [sp, #0x28]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	strh	w2, [sp, #0x30]
               	ldr	x1, [x5, x0, lsl #3]
               	sxth	x1, w1
               	mul	x3, x1, x4
               	asr	x3, x3, #34
               	add	x3, x3, x3, lsr #63
               	ldrsh	x6, [sp, #0x30]
               	sdiv	w6, w1, w6
               	cmp	w3, w6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsh	x6, [sp, #0x30]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x8000            // =-32768
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	strh	w2, [sp, #0x38]
               	ldr	x1, [x4, x0, lsl #3]
               	sxth	x1, w1
               	add	x3, x1, x1, lsr #49
               	asr	x3, x3, #15
               	neg	x3, x3
               	ldrsh	x5, [sp, #0x38]
               	sdiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldrsh	x5, [sp, #0x38]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x5, #0xaaab             // =43691
               	movk	x5, #0xaaaa, lsl #16
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	str	w2, [sp, #0x40]
               	ldr	x1, [x6, x0, lsl #3]
               	mov	w3, w1
               	mul	x4, x3, x5
               	lsr	x4, x4, #33
               	ldr	w7, [sp, #0x40]
               	udiv	w7, w1, w7
               	cmp	w4, w7
               	b.ne	<addr>
               	msub	x3, x4, x2, x3
               	ldr	w4, [sp, #0x40]
               	udiv	w17, w1, w4
               	msub	w1, w17, w4, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x80000000         // =2147483648
               	str	w1, [sp, #0x48]
               	ldr	x1, [x4, x0, lsl #3]
               	mov	w2, w1
               	lsr	x3, x2, #31
               	ldr	w5, [sp, #0x48]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	sub	x2, x2, x3, lsl #31
               	ldr	w3, [sp, #0x48]
               	udiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xfffd             // =65533
               	movk	x2, #0xffff, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x3               // =-3
               	str	w1, [sp, #0x50]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0x50]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	w5, [sp, #0x50]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x2, [sp, #0x58]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x3, x1, x4
               	asr	x3, x3, #32
               	add	x3, x3, x3, lsr #63
               	ldr	x6, [sp, #0x58]
               	sdiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x58]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #-0x1               // =-1
               	str	x1, [sp, #0x60]
               	ldr	x1, [x2, x0, lsl #3]
               	sxtw	x1, w1
               	neg	x3, x1
               	ldr	x4, [sp, #0x60]
               	sdiv	x4, x1, x4
               	cmp	x3, x4
               	b.ne	<addr>
               	ldr	x3, [sp, #0x60]
               	sdiv	x17, x1, x3
               	msub	x1, x17, x3, x1
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x100000000        // =4294967296
               	str	x1, [sp, #0x68]
               	ldr	x1, [x2, x0, lsl #3]
               	sxtw	x1, w1
               	ldr	x3, [sp, #0x68]
               	sdiv	x3, x1, x3
               	cbnz	x3, <addr>
               	ldr	x3, [sp, #0x68]
               	sdiv	x17, x1, x3
               	msub	x3, x17, x3, x1
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x80000000        // =-2147483648
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x2, [sp, #0x70]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	add	x3, x1, x1, lsr #33
               	asr	x3, x3, #31
               	neg	x3, x3
               	ldr	x5, [sp, #0x70]
               	sdiv	x5, x1, x5
               	cmp	x3, x5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x5, [sp, #0x70]
               	sdiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x7                // =7
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x2, [sp, #0x78]
               	ldr	x1, [x5, x0, lsl #3]
               	mov	w1, w1
               	mul	x3, x1, x4
               	lsr	x3, x3, #32
               	sub	x6, x1, x3
               	add	x3, x3, x6, lsr #1
               	lsr	x3, x3, #2
               	ldr	x6, [sp, #0x78]
               	sdiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x78]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7               // =-7
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	movk	x4, #0x9249, lsl #32
               	movk	x4, #0x4924, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x2, [sp, #0x80]
               	ldr	x1, [x5, x0, lsl #3]
               	mov	w1, w1
               	smulh	x3, x1, x4
               	asr	x3, x3, #1
               	add	x3, x3, x3, lsr #63
               	neg	x3, x3
               	ldr	x6, [sp, #0x80]
               	sdiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x80]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xffffffff         // =4294967295
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	x2, [sp, #0x88]
               	ldr	x1, [x4, x0, lsl #3]
               	mov	w1, w1
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	x5, [sp, #0x88]
               	sdiv	x5, x1, x5
               	cmp	x3, x5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x5, [sp, #0x88]
               	sdiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret

<fixed>:
               	sxtw	x0, w0
               	mov	x17, #0x2493            // =9363
               	movk	x17, #0x9249, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #34
               	add	x1, x1, x1, lsr #63
               	mov	w0, w0
               	lsr	x2, x0, #3
               	mov	x17, #0x4dd3            // =19923
               	movk	x17, #0x1062, lsl #16
               	mul	x2, x2, x17
               	lsr	x2, x2, #35
               	mov	x3, #0x3e8              // =1000
               	msub	x0, x2, x3, x0
               	add	x0, x1, x0
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	str	xzr, [x20]
               	mov	x0, #0x1                // =1
               	str	x0, [x20, #0x8]
               	mov	x0, #-0x1               // =-1
               	str	x0, [x20, #0x10]
               	mov	x0, #0x2                // =2
               	str	x0, [x20, #0x18]
               	mov	x0, #-0x2               // =-2
               	str	x0, [x20, #0x20]
               	mov	x0, #0x7fffffff         // =2147483647
               	str	x0, [x20, #0x28]
               	mov	x0, #-0x80000000        // =-2147483648
               	str	x0, [x20, #0x30]
               	mov	x0, #0x7fffffffffffffff // =9223372036854775807
               	str	x0, [x20, #0x38]
               	mov	x0, #-0x8000000000000000 // =-9223372036854775808
               	str	x0, [x20, #0x40]
               	mov	x0, #0xffffffff         // =4294967295
               	str	x0, [x20, #0x48]
               	mov	x0, #0x80000000         // =2147483648
               	str	x0, [x20, #0x50]
               	mov	x0, #0x7f               // =127
               	str	x0, [x20, #0x58]
               	mov	x0, #-0x80              // =-128
               	str	x0, [x20, #0x60]
               	mov	x0, #0xff               // =255
               	str	x0, [x20, #0x68]
               	mov	x0, #-0x8000            // =-32768
               	str	x0, [x20, #0x70]
               	mov	x0, #0xffff             // =65535
               	str	x0, [x20, #0x78]
               	mov	x0, #0xbc00             // =48128
               	movk	x0, #0xbf46, lsl #16
               	movk	x0, #0xee21, lsl #32
               	movk	x0, #0x2cea, lsl #48
               	str	x0, [x20, #0x80]
               	mov	x0, #0x8d4f             // =36175
               	movk	x0, #0x1a1a, lsl #16
               	movk	x0, #0x754d, lsl #32
               	movk	x0, #0xaa80, lsl #48
               	str	x0, [x20, #0x88]
               	mov	x0, #0x8932             // =35122
               	movk	x0, #0x6d27, lsl #16
               	movk	x0, #0x904a, lsl #32
               	movk	x0, #0xb3c4, lsl #48
               	str	x0, [x20, #0x90]
               	mov	x0, #0x6d19             // =27929
               	movk	x0, #0x7684, lsl #16
               	movk	x0, #0xcf42, lsl #32
               	movk	x0, #0xbc69, lsl #48
               	str	x0, [x20, #0x98]
               	mov	x0, #0x15b4             // =5556
               	movk	x0, #0x6a5b, lsl #16
               	movk	x0, #0x2fd5, lsl #32
               	movk	x0, #0x377b, lsl #48
               	str	x0, [x20, #0xa0]
               	mov	x0, #0x9df3             // =40435
               	movk	x0, #0xeaf2, lsl #16
               	movk	x0, #0x15de, lsl #32
               	movk	x0, #0x64d8, lsl #48
               	str	x0, [x20, #0xa8]
               	mov	x0, #0xd206             // =53766
               	movk	x0, #0xb2d7, lsl #16
               	movk	x0, #0x100d, lsl #32
               	movk	x0, #0xf66e, lsl #48
               	str	x0, [x20, #0xb0]
               	mov	x0, #0x665d             // =26205
               	movk	x0, #0x7e06, lsl #16
               	movk	x0, #0xe6a5, lsl #32
               	movk	x0, #0x1069, lsl #48
               	str	x0, [x20, #0xb8]
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x21, #0x0               // =0
               	str	w21, [sp, #0x28]
               	mov	x0, #0x7                // =7
               	str	w0, [sp, #0x30]
               	mov	x0, #0x3e8              // =1000
               	str	w0, [sp, #0x38]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x22, x21
               	b	<addr>
               	add	x22, x22, #0x1
               	cmp	w22, #0x18
               	b.ge	<addr>
               	ldr	x0, [x20, x22, lsl #3]
               	sxtw	x23, w0
               	mov	x1, #0x7                // =7
               	mov	x2, #0x3e8              // =1000
               	bl	<addr>
               	ldrsw	x1, [sp, #0x30]
               	sdiv	w1, w23, w1
               	ldr	w2, [sp, #0x38]
               	udiv	w17, w23, w2
               	msub	w2, w17, w2, w23
               	add	x1, x1, x2
               	cmp	w0, w1
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x28]
               	cbz	x0, <addr>
               	mov	x0, #0x0                // =0
               	sdiv	x0, x23, x0
               	add	x0, x0, x23
               	add	x21, x21, x0
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x21, [x0, #0xe0]
               	mov	x0, x21
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
