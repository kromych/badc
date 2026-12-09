
strength_reduce_compound_divmod.aarch64:	file format elf64-littleaarch64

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

<plain>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xe0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xa                // =10
               	str	w1, [sp]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	msub	x6, x2, x3, x1
               	ldrsw	x7, [sp]
               	sdiv	w7, w1, w7
               	ldrsw	x8, [sp]
               	sdiv	w17, w1, w8
               	msub	w1, w17, w8, w1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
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
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0x8]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	msub	x6, x2, x3, x1
               	ldrsw	x7, [sp, #0x8]
               	sdiv	w7, w1, w7
               	ldrsw	x8, [sp, #0x8]
               	sdiv	w17, w1, w8
               	msub	w1, w17, w8, w1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x7               // =-7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x7               // =-7
               	str	w1, [sp, #0x10]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	msub	x6, x2, x3, x1
               	ldrsw	x7, [sp, #0x10]
               	sdiv	w7, w1, w7
               	ldrsw	x8, [sp, #0x10]
               	sdiv	w17, w1, w8
               	msub	w1, w17, w8, w1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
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
               	mov	x1, #0x10               // =16
               	str	w1, [sp, #0x18]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	lsr	x2, x1, #60
               	add	x3, x1, x2
               	asr	x5, x3, #4
               	and	x3, x3, #0xf
               	sub	x2, x3, x2
               	ldrsw	x3, [sp, #0x18]
               	sdiv	w3, w1, w3
               	ldrsw	x6, [sp, #0x18]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w5, w3
               	b.ne	<addr>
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
               	mov	x1, #-0x10              // =-16
               	str	w1, [sp, #0x20]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	lsr	x2, x1, #60
               	add	x3, x1, x2
               	asr	x5, x3, #4
               	neg	x5, x5
               	and	x3, x3, #0xf
               	sub	x2, x3, x2
               	ldrsw	x3, [sp, #0x20]
               	sdiv	w3, w1, w3
               	ldrsw	x6, [sp, #0x20]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w5, w3
               	b.ne	<addr>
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
               	str	w1, [sp, #0x28]
               	ldr	x1, [x2, x0, lsl #3]
               	ldrsw	x3, [sp, #0x28]
               	sdiv	w3, w1, w3
               	ldrsw	x4, [sp, #0x28]
               	sdiv	w17, w1, w4
               	msub	w4, w17, w4, w1
               	cmp	w1, w3
               	b.ne	<addr>
               	cbnz	w4, <addr>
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
               	str	w1, [sp, #0x30]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	w1, w2
               	b.eq	<addr>
               	neg	x4, x1
               	ldrsw	x5, [sp, #0x30]
               	sdiv	w5, w1, w5
               	ldrsw	x6, [sp, #0x30]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w4, w5
               	b.ne	<addr>
               	cbz	w1, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7fffffff         // =2147483647
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x7fffffff         // =2147483647
               	str	w1, [sp, #0x38]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	add	x2, x1, x1, lsl #30
               	asr	x2, x2, #61
               	add	x2, x2, x2, lsr #63
               	msub	x5, x2, x3, x1
               	ldrsw	x6, [sp, #0x38]
               	sdiv	w6, w1, w6
               	ldrsw	x7, [sp, #0x38]
               	sdiv	w17, w1, w7
               	msub	w1, w17, w7, w1
               	cmp	w2, w6
               	b.ne	<addr>
               	cmp	w5, w1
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
               	mov	x1, #-0x80000000        // =-2147483648
               	str	w1, [sp, #0x40]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	lsr	x2, x1, #33
               	add	x3, x1, x2
               	asr	x5, x3, #31
               	neg	x5, x5
               	and	x3, x3, #0x7fffffff
               	sub	x2, x3, x2
               	ldrsw	x3, [sp, #0x40]
               	sdiv	w3, w1, w3
               	ldrsw	x6, [sp, #0x40]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w5, w3
               	b.ne	<addr>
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
               	mov	x4, #0xa                // =10
               	mov	x5, #0x6667             // =26215
               	movk	x5, #0x6666, lsl #16
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x1, #0xa                // =10
               	str	w1, [sp, #0x48]
               	ldr	x1, [x6, x0, lsl #3]
               	mov	w2, w1
               	lsr	x3, x2, #1
               	mul	x3, x3, x5
               	lsr	x3, x3, #33
               	msub	x2, x3, x4, x2
               	ldr	w7, [sp, #0x48]
               	udiv	w7, w1, w7
               	ldr	w8, [sp, #0x48]
               	udiv	w17, w1, w8
               	msub	w1, w17, w8, w1
               	cmp	w3, w7
               	b.ne	<addr>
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
               	mov	x4, #0x7                // =7
               	mov	x5, #0x4925             // =18725
               	movk	x5, #0x2492, lsl #16
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0x50]
               	ldr	x1, [x6, x0, lsl #3]
               	mov	w2, w1
               	mul	x3, x2, x5
               	lsr	x3, x3, #32
               	sub	x7, x2, x3
               	add	x3, x3, x7, lsr #1
               	lsr	x3, x3, #2
               	msub	x2, x3, x4, x2
               	ldr	w7, [sp, #0x50]
               	udiv	w7, w1, w7
               	ldr	w8, [sp, #0x50]
               	udiv	w17, w1, w8
               	msub	w1, w17, w8, w1
               	cmp	w3, w7
               	b.ne	<addr>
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
               	mov	x1, #0x8                // =8
               	str	w1, [sp, #0x58]
               	ldr	x1, [x2, x0, lsl #3]
               	mov	w3, w1
               	lsr	x3, x3, #3
               	and	x4, x1, #0x7
               	ldr	w5, [sp, #0x58]
               	udiv	w5, w1, w5
               	ldr	w6, [sp, #0x58]
               	udiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w5
               	b.ne	<addr>
               	cmp	w4, w1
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
               	str	w1, [sp, #0x60]
               	ldr	x1, [x2, x0, lsl #3]
               	ldr	w3, [sp, #0x60]
               	udiv	w3, w1, w3
               	ldr	w4, [sp, #0x60]
               	udiv	w17, w1, w4
               	msub	w4, w17, w4, w1
               	cmp	w1, w3
               	b.ne	<addr>
               	cbnz	w4, <addr>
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
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	w2, [sp, #0x68]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	w1, w2
               	cset	x4, hs
               	cmp	w1, w2
               	cset	x5, hs
               	add	x5, x5, x5, lsl #31
               	sub	x5, x1, x5
               	ldr	w6, [sp, #0x68]
               	udiv	w6, w1, w6
               	ldr	w7, [sp, #0x68]
               	udiv	w17, w1, w7
               	msub	w1, w17, w7, w1
               	cmp	w4, w6
               	b.ne	<addr>
               	cmp	w5, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x2800             // =10240
               	movk	x2, #0xee6b, lsl #16
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	str	w2, [sp, #0x70]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	w1, w2
               	cset	x4, hs
               	cmp	w1, w2
               	cset	x5, hs
               	msub	x5, x5, x2, x1
               	ldr	w6, [sp, #0x70]
               	udiv	w6, w1, w6
               	ldr	w7, [sp, #0x70]
               	udiv	w17, w1, w7
               	msub	w1, w17, w7, w1
               	cmp	w4, w6
               	b.ne	<addr>
               	cmp	w5, w1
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
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x1, #0xffffffff         // =4294967295
               	str	w1, [sp, #0x78]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	w1, w2
               	cset	x4, hs
               	cmp	w1, w2
               	cset	x5, hs
               	msub	x5, x5, x2, x1
               	ldr	w6, [sp, #0x78]
               	udiv	w6, w1, w6
               	ldr	w7, [sp, #0x78]
               	udiv	w17, w1, w7
               	msub	w1, w17, w7, w1
               	cmp	w4, w6
               	b.ne	<addr>
               	cmp	w5, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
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
               	mov	x1, #0xa                // =10
               	str	x1, [sp, #0x80]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x2, x1, x5
               	asr	x2, x2, #2
               	add	x2, x2, x2, lsr #63
               	msub	x7, x2, x3, x1
               	ldr	x8, [sp, #0x80]
               	sdiv	x8, x1, x8
               	ldr	x9, [sp, #0x80]
               	sdiv	x17, x1, x9
               	msub	x1, x17, x9, x1
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x3e8             // =-1000
               	mov	x4, #0xf7cf             // =63439
               	movk	x4, #0xe353, lsl #16
               	movk	x4, #0x9ba5, lsl #32
               	movk	x4, #0x20c4, lsl #48
               	mov	x5, #0x5555555555555555 // =6148914691236517205
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #-0x3e8             // =-1000
               	str	x1, [sp, #0x88]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x5
               	b.eq	<addr>
               	smulh	x2, x1, x4
               	asr	x2, x2, #7
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	msub	x7, x2, x3, x1
               	ldr	x8, [sp, #0x88]
               	sdiv	x8, x1, x8
               	ldr	x9, [sp, #0x88]
               	sdiv	x17, x1, x9
               	msub	x1, x17, x9, x1
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #0x1000             // =4096
               	str	x1, [sp, #0x90]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	asr	x2, x1, #63
               	lsr	x2, x2, #52
               	add	x3, x1, x2
               	asr	x6, x3, #12
               	and	x3, x3, #0xfff
               	sub	x2, x3, x2
               	ldr	x3, [sp, #0x90]
               	sdiv	x3, x1, x3
               	ldr	x7, [sp, #0x90]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x6, x3
               	b.ne	<addr>
               	cmp	x2, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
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
               	str	x1, [sp, #0x98]
               	ldr	x1, [x3, x0, lsl #3]
               	cmp	x1, x2
               	b.eq	<addr>
               	neg	x4, x1
               	ldr	x5, [sp, #0x98]
               	sdiv	x5, x1, x5
               	ldr	x6, [sp, #0x98]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x4, x5
               	b.ne	<addr>
               	cbz	x1, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	str	x1, [sp, #0xa0]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	asr	x2, x1, #63
               	lsr	x2, x2, #1
               	add	x3, x1, x2
               	asr	x6, x3, #63
               	neg	x6, x6
               	and	x3, x3, #0x7fffffffffffffff
               	sub	x2, x3, x2
               	ldr	x3, [sp, #0xa0]
               	sdiv	x3, x1, x3
               	ldr	x7, [sp, #0xa0]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	x6, x3
               	b.ne	<addr>
               	cmp	x2, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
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
               	mov	x1, #0xa                // =10
               	str	x1, [sp, #0xa8]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	lsr	x2, x1, #1
               	umulh	x2, x2, x5
               	lsr	x2, x2, #1
               	msub	x7, x2, x3, x1
               	ldr	x8, [sp, #0xa8]
               	udiv	x8, x1, x8
               	ldr	x9, [sp, #0xa8]
               	udiv	x17, x1, x9
               	msub	x1, x17, x9, x1
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x1, #0x0                // =0
               	mov	x3, #0x7                // =7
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
               	mov	x0, #0x7                // =7
               	str	x0, [sp, #0xb0]
               	ldr	x0, [x6, x1, lsl #3]
               	cmp	x0, x5
               	b.eq	<addr>
               	umulh	x2, x0, x4
               	sub	x7, x0, x2
               	add	x2, x2, x7, lsr #1
               	lsr	x2, x2, #2
               	msub	x7, x2, x3, x0
               	ldr	x8, [sp, #0xb0]
               	udiv	x8, x0, x8
               	ldr	x9, [sp, #0xb0]
               	udiv	x17, x0, x9
               	msub	x0, x17, x9, x0
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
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
               	mov	x1, #-0x7fffffffffffffff // =-9223372036854775807
               	str	x1, [sp, #0xb8]
               	ldr	x1, [x5, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	cmp	x1, x2
               	cset	x3, hs
               	msub	x6, x3, x2, x1
               	ldr	x7, [sp, #0xb8]
               	udiv	x7, x1, x7
               	ldr	x8, [sp, #0xb8]
               	udiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	x3, x7
               	b.ne	<addr>
               	cmp	x6, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x1, #0x0                // =0
               	mov	x3, #0xd70b             // =55051
               	movk	x3, #0x70a3, lsl #16
               	movk	x3, #0xa3d, lsl #32
               	movk	x3, #0xa3d7, lsl #48
               	mov	x4, #0x64               // =100
               	mov	x5, #0x5555555555555555 // =6148914691236517205
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.ge	<addr>
               	mov	x0, #0x64               // =100
               	str	x0, [sp, #0xc0]
               	ldr	x0, [x6, x1, lsl #3]
               	cmp	x0, x5
               	b.eq	<addr>
               	smulh	x2, x0, x3
               	add	x2, x2, x0
               	asr	x2, x2, #6
               	add	x2, x2, x2, lsr #63
               	msub	x7, x2, x4, x0
               	ldr	x8, [sp, #0xc0]
               	sdiv	x8, x0, x8
               	ldr	x9, [sp, #0xc0]
               	sdiv	x17, x0, x9
               	msub	x0, x17, x9, x0
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x3               // =-3
               	mov	x4, #0x5555555555555555 // =6148914691236517205
               	mov	x5, #0x5556             // =21846
               	movk	x5, #0x5555, lsl #16
               	movk	x5, #0x5555, lsl #32
               	movk	x5, #0x5555, lsl #48
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #-0x3               // =-3
               	str	x1, [sp, #0xc8]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x2, x1, x5
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	msub	x7, x2, x3, x1
               	ldr	x8, [sp, #0xc8]
               	sdiv	x8, x1, x8
               	ldr	x9, [sp, #0xc8]
               	sdiv	x17, x1, x9
               	msub	x1, x17, x9, x1
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x64               // =100
               	mov	x4, #0xf5c3             // =62915
               	movk	x4, #0x5c28, lsl #16
               	movk	x4, #0xc28f, lsl #32
               	movk	x4, #0x28f5, lsl #48
               	mov	x5, #0x5555555555555555 // =6148914691236517205
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.ge	<addr>
               	mov	x1, #0x64               // =100
               	str	x1, [sp, #0xd0]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x5
               	b.eq	<addr>
               	lsr	x2, x1, #2
               	umulh	x2, x2, x4
               	lsr	x2, x2, #2
               	msub	x7, x2, x3, x1
               	ldr	x8, [sp, #0xd0]
               	udiv	x8, x1, x8
               	ldr	x9, [sp, #0xd0]
               	udiv	x17, x1, x9
               	msub	x1, x17, x9, x1
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x1, #0x0                // =0
               	mov	x3, #0x7                // =7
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
               	mov	x0, #0x7                // =7
               	str	x0, [sp, #0xd8]
               	ldr	x0, [x6, x1, lsl #3]
               	cmp	x0, x5
               	b.eq	<addr>
               	umulh	x2, x0, x4
               	sub	x7, x0, x2
               	add	x2, x2, x7, lsr #1
               	lsr	x2, x2, #2
               	msub	x7, x2, x3, x0
               	ldr	x8, [sp, #0xd8]
               	udiv	x8, x0, x8
               	ldr	x9, [sp, #0xd8]
               	udiv	x17, x0, x9
               	msub	x0, x17, x9, x0
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x0
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	sp, sp, #0xe0
               	ldp	x29, x30, [sp], #0x10
               	ret

<converted>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xb0
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x5556             // =21846
               	movk	x3, #0x5555, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x8]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtb	x1, w1
               	mul	x2, x1, x3
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x5, x2, x2, lsl #1
               	sub	x5, x1, x5
               	ldrsw	x6, [sp, #0x8]
               	sdiv	x6, x1, x6
               	sxtb	x6, w6
               	ldrsw	x7, [sp, #0x8]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	w2, w6
               	b.ne	<addr>
               	cmp	w5, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x5               // =-5
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x5               // =-5
               	str	w1, [sp, #0x10]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtb	x1, w1
               	mul	x2, x1, x4
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	msub	x6, x2, x3, x1
               	ldrsw	x7, [sp, #0x10]
               	sdiv	x7, x1, x7
               	sxtb	x7, w7
               	ldrsw	x8, [sp, #0x10]
               	sdiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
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
               	str	w1, [sp, #0x18]
               	ldr	x1, [x2, x0, lsl #3]
               	sxtb	x1, w1
               	neg	x3, x1
               	sxtb	x3, w3
               	ldrsw	x4, [sp, #0x18]
               	sdiv	x4, x1, x4
               	sxtb	x4, w4
               	ldrsw	x5, [sp, #0x18]
               	sdiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	w3, w4
               	b.ne	<addr>
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x5556             // =21846
               	movk	x3, #0x5555, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x20]
               	ldr	x1, [x4, x0, lsl #3]
               	and	x1, x1, #0xff
               	mul	x2, x1, x3
               	lsr	x2, x2, #32
               	add	x5, x2, x2, lsl #1
               	sub	x5, x1, x5
               	ldrsw	x6, [sp, #0x20]
               	sdiv	x6, x1, x6
               	and	x6, x6, #0xff
               	ldrsw	x7, [sp, #0x20]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	w2, w6
               	b.ne	<addr>
               	cmp	w5, w1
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
               	mov	x1, #0x10               // =16
               	str	w1, [sp, #0x28]
               	ldr	x1, [x2, x0, lsl #3]
               	and	x1, x1, #0xff
               	lsr	x3, x1, #4
               	and	x4, x1, #0xf
               	ldrsw	x5, [sp, #0x28]
               	sdiv	x5, x1, x5
               	and	x5, x5, #0xff
               	ldrsw	x6, [sp, #0x28]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	w3, w5
               	b.ne	<addr>
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x7               // =-7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x7               // =-7
               	str	w1, [sp, #0x30]
               	ldr	x1, [x5, x0, lsl #3]
               	and	x1, x1, #0xff
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	and	x6, x2, #0xff
               	msub	x2, x2, x3, x1
               	ldrsw	x7, [sp, #0x30]
               	sdiv	x7, x1, x7
               	and	x7, x7, #0xff
               	ldrsw	x8, [sp, #0x30]
               	sdiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w6, w7
               	b.ne	<addr>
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
               	mov	x3, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xa                // =10
               	str	w1, [sp, #0x38]
               	ldr	x1, [x5, x0, lsl #3]
               	sxth	x1, w1
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	msub	x6, x2, x3, x1
               	ldrsw	x7, [sp, #0x38]
               	sdiv	x7, x1, x7
               	sxth	x7, w7
               	ldrsw	x8, [sp, #0x38]
               	sdiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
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
               	str	w1, [sp, #0x40]
               	ldr	x1, [x2, x0, lsl #3]
               	sxth	x1, w1
               	neg	x3, x1
               	sxth	x3, w3
               	ldrsw	x4, [sp, #0x40]
               	sdiv	x4, x1, x4
               	sxth	x4, w4
               	ldrsw	x5, [sp, #0x40]
               	sdiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	w3, w4
               	b.ne	<addr>
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x3e8              // =1000
               	mov	x4, #0x8938             // =35128
               	movk	x4, #0x41, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x3e8              // =1000
               	str	w1, [sp, #0x48]
               	ldr	x1, [x5, x0, lsl #3]
               	and	x1, x1, #0xffff
               	mul	x2, x1, x4
               	lsr	x2, x2, #32
               	msub	x6, x2, x3, x1
               	ldrsw	x7, [sp, #0x48]
               	sdiv	x7, x1, x7
               	and	x7, x7, #0xffff
               	ldrsw	x8, [sp, #0x48]
               	sdiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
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
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0x50]
               	ldr	x1, [x5, x0, lsl #3]
               	and	x1, x1, #0xffff
               	mul	x2, x1, x4
               	lsr	x2, x2, #32
               	msub	x6, x2, x3, x1
               	ldr	w7, [sp, #0x50]
               	udiv	w7, w1, w7
               	ldr	w8, [sp, #0x50]
               	udiv	w17, w1, w8
               	msub	w1, w17, w8, w1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x4, #0xaaab             // =43691
               	movk	x4, #0xaaaa, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x58]
               	ldr	x1, [x5, x0, lsl #3]
               	mov	w2, w1
               	mul	x3, x2, x4
               	lsr	x3, x3, #33
               	add	x6, x3, x3, lsl #1
               	sub	x2, x2, x6
               	ldr	w6, [sp, #0x58]
               	udiv	w6, w1, w6
               	ldr	w7, [sp, #0x58]
               	udiv	w17, w1, w7
               	msub	w1, w17, w7, w1
               	cmp	w3, w6
               	b.ne	<addr>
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
               	mov	x1, #0x80000000         // =2147483648
               	str	w1, [sp, #0x60]
               	ldr	x1, [x2, x0, lsl #3]
               	mov	w3, w1
               	lsr	x3, x3, #31
               	and	x4, x1, #0x7fffffff
               	ldr	w5, [sp, #0x60]
               	udiv	w5, w1, w5
               	ldr	w6, [sp, #0x60]
               	udiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w3, w5
               	b.ne	<addr>
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x5556             // =21846
               	movk	x3, #0x5555, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0x68]
               	ldr	x1, [x4, x0, lsl #3]
               	sxtw	x1, w1
               	mul	x2, x1, x3
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	add	x5, x2, x2, lsl #1
               	sub	x5, x1, x5
               	ldr	x6, [sp, #0x68]
               	sdiv	x6, x1, x6
               	ldr	x7, [sp, #0x68]
               	sdiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	cmp	w2, w6
               	b.ne	<addr>
               	cmp	w5, w1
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
               	mov	x1, #0x100000000        // =4294967296
               	str	x1, [sp, #0x70]
               	ldr	x1, [x2, x0, lsl #3]
               	sxtw	x1, w1
               	ldr	x3, [sp, #0x70]
               	sdiv	x3, x1, x3
               	ldr	x4, [sp, #0x70]
               	sdiv	x17, x1, x4
               	msub	x4, x17, x4, x1
               	cbnz	w3, <addr>
               	cmp	w1, w4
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
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	movk	x4, #0x4924, lsl #32
               	movk	x4, #0x2492, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	x1, [sp, #0x78]
               	ldr	x1, [x5, x0, lsl #3]
               	sxtw	x1, w1
               	umulh	x2, x1, x4
               	sub	x6, x1, x2
               	add	x2, x2, x6, lsr #1
               	lsr	x2, x2, #2
               	msub	x6, x2, x3, x1
               	ldr	x7, [sp, #0x78]
               	udiv	x7, x1, x7
               	ldr	x8, [sp, #0x78]
               	udiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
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
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	x1, [sp, #0x80]
               	ldr	x1, [x5, x0, lsl #3]
               	mov	w1, w1
               	mul	x2, x1, x4
               	lsr	x2, x2, #32
               	sub	x6, x1, x2
               	add	x2, x2, x6, lsr #1
               	lsr	x2, x2, #2
               	msub	x6, x2, x3, x1
               	ldr	x7, [sp, #0x80]
               	sdiv	x7, x1, x7
               	ldr	x8, [sp, #0x80]
               	sdiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x7               // =-7
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	movk	x4, #0x9249, lsl #32
               	movk	x4, #0x4924, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x7               // =-7
               	str	x1, [sp, #0x88]
               	ldr	x1, [x5, x0, lsl #3]
               	mov	w1, w1
               	smulh	x2, x1, x4
               	asr	x2, x2, #1
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	msub	x6, x2, x3, x1
               	ldr	x7, [sp, #0x88]
               	sdiv	x7, x1, x7
               	ldr	x8, [sp, #0x88]
               	sdiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xa                // =10
               	str	x1, [sp, #0x90]
               	ldr	x1, [x5, x0, lsl #3]
               	mov	w1, w1
               	lsr	x2, x1, #1
               	mul	x2, x2, x4
               	lsr	x2, x2, #33
               	msub	x6, x2, x3, x1
               	ldr	x7, [sp, #0x90]
               	udiv	x7, x1, x7
               	ldr	x8, [sp, #0x90]
               	udiv	x17, x1, x8
               	msub	x1, x17, x8, x1
               	cmp	w2, w7
               	b.ne	<addr>
               	cmp	w6, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xe38f             // =58255
               	movk	x3, #0x8e38, lsl #16
               	movk	x3, #0x38e3, lsl #32
               	movk	x3, #0xe38e, lsl #48
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x9                // =9
               	str	x1, [sp, #0x98]
               	ldr	x1, [x4, x0, lsl #3]
               	sxth	x1, w1
               	umulh	x2, x1, x3
               	lsr	x2, x2, #3
               	sxth	x5, w2
               	add	x2, x2, x2, lsl #3
               	sub	x2, x1, x2
               	ldr	x6, [sp, #0x98]
               	udiv	x6, x1, x6
               	sxth	x6, w6
               	ldr	x7, [sp, #0x98]
               	udiv	x17, x1, x7
               	msub	x1, x17, x7, x1
               	sxth	x1, w1
               	cmp	w5, w6
               	b.ne	<addr>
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
               	mov	x3, #-0xa               // =-10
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
               	mov	x1, #-0xa               // =-10
               	str	w1, [sp, #0xa0]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	smulh	x2, x1, x5
               	asr	x2, x2, #2
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	msub	x7, x2, x3, x1
               	ldrsw	x8, [sp, #0xa0]
               	sdiv	x8, x1, x8
               	ldrsw	x9, [sp, #0xa0]
               	sdiv	x17, x1, x9
               	msub	x1, x17, x9, x1
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x1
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
               	mov	x3, #0xa                // =10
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
               	mov	x1, #0xa                // =10
               	str	w1, [sp, #0xa8]
               	ldr	x1, [x6, x0, lsl #3]
               	cmp	x1, x4
               	b.eq	<addr>
               	lsr	x2, x1, #1
               	umulh	x2, x2, x5
               	lsr	x2, x2, #1
               	msub	x7, x2, x3, x1
               	ldrsw	x8, [sp, #0xa8]
               	udiv	x8, x1, x8
               	ldrsw	x9, [sp, #0xa8]
               	udiv	x17, x1, x9
               	msub	x1, x17, x9, x1
               	cmp	x2, x8
               	b.ne	<addr>
               	cmp	x7, x1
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

<main>:
               	str	x20, [sp, #-0xb0]!
               	stp	x29, x30, [sp, #0xa0]
               	add	x29, sp, #0xa0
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
               	mov	x0, #0x7f               // =127
               	str	x0, [x20, #0x50]
               	mov	x0, #-0x80              // =-128
               	str	x0, [x20, #0x58]
               	mov	x0, #0xff               // =255
               	str	x0, [x20, #0x60]
               	mov	x0, #0x7fff             // =32767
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
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	bl	<addr>
               	cbz	w0, <addr>
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x4, #0xa                // =10
               	mov	x1, #0x6667             // =26215
               	movk	x1, #0x6666, lsl #16
               	mov	x0, #0x0                // =0
               	ldr	x2, [x20, x0, lsl #3]
               	str	w2, [sp, #0x78]
               	ldr	x2, [x20, x0, lsl #3]
               	str	w2, [sp, #0x80]
               	mov	x2, #0xa                // =10
               	str	w2, [sp, #0x88]
               	ldrsw	x2, [sp, #0x78]
               	mul	x2, x2, x1
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	str	w2, [sp, #0x78]
               	ldrsw	x2, [sp, #0x80]
               	ldrsw	x3, [sp, #0x88]
               	sdiv	x2, x2, x3
               	str	w2, [sp, #0x80]
               	ldrsw	x2, [sp, #0x78]
               	ldrsw	x3, [sp, #0x80]
               	cmp	w2, w3
               	b.ne	<addr>
               	ldr	x2, [x20, x0, lsl #3]
               	str	w2, [sp, #0x78]
               	ldr	x2, [x20, x0, lsl #3]
               	str	w2, [sp, #0x80]
               	ldrsw	x2, [sp, #0x78]
               	mul	x3, x2, x1
               	asr	x3, x3, #34
               	add	x3, x3, x3, lsr #63
               	msub	x2, x3, x4, x2
               	str	w2, [sp, #0x78]
               	ldrsw	x2, [sp, #0x80]
               	ldrsw	x3, [sp, #0x88]
               	sdiv	x17, x2, x3
               	msub	x2, x17, x3, x2
               	str	w2, [sp, #0x80]
               	ldrsw	x2, [sp, #0x78]
               	ldrsw	x3, [sp, #0x80]
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x1, sp, #0x18
               	mov	x0, #0x0                // =0
               	ldr	x3, [x20, x0, lsl #3]
               	str	w3, [x1, x0, lsl #2]
               	add	x3, x0, #0x1
               	ldr	x4, [x20, x3, lsl #3]
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x0, #0x2
               	ldr	x4, [x2, x3, lsl #3]
               	str	w4, [x1, x3, lsl #2]
               	add	x3, x0, #0x3
               	ldr	x4, [x2, x3, lsl #3]
               	str	w4, [x1, x3, lsl #2]
               	add	x0, x0, #0x4
               	cmp	w0, #0x18
               	b.lt	<addr>
               	mov	x5, #-0x9               // =-9
               	mov	x4, #0x8e39             // =36409
               	movk	x4, #0x38e3, lsl #16
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	add	x2, sp, #0x18
               	mov	x0, #0x0                // =0
               	mov	x1, #-0x9               // =-9
               	str	w1, [sp, #0x90]
               	ldr	x1, [x6, x0, lsl #3]
               	ldrsw	x3, [sp, #0x90]
               	sdiv	w1, w1, w3
               	sxtw	x3, w1
               	ldrsw	x1, [x2, x0, lsl #2]
               	mul	x1, x1, x4
               	asr	x1, x1, #33
               	add	x1, x1, x1, lsr #63
               	neg	x1, x1
               	str	w1, [x2, x0, lsl #2]
               	cmp	w1, w3
               	b.ne	<addr>
               	cmp	w1, w3
               	b.ne	<addr>
               	ldrsw	x7, [sp, #0x90]
               	sdiv	x17, x3, x7
               	msub	x7, x17, x7, x3
               	mul	x3, x1, x4
               	asr	x3, x3, #33
               	add	x3, x3, x3, lsr #63
               	neg	x3, x3
               	msub	x1, x3, x5, x1
               	str	w1, [x2, x0, lsl #2]
               	cmp	w1, w7
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xe0]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0xe0]
               	mov	x3, #0x5556             // =21846
               	movk	x3, #0x5555, lsl #16
               	mov	x6, #0x5556             // =21846
               	movk	x6, #0x5555, lsl #16
               	movk	x6, #0x5555, lsl #32
               	movk	x6, #0x5555, lsl #48
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x5, #0x3                // =3
               	str	w5, [sp, #0x98]
               	ldr	x5, [x4, x1, lsl #3]
               	and	x7, x5, #0x7ff
               	and	x8, x0, #0xfffffffffffff800
               	orr	x7, x8, x7
               	and	x0, x0, #0xffffffff00000000
               	orr	x8, x0, x7
               	ubfx	x0, x5, #0, #11
               	and	x9, x2, #0xfffffffffffff800
               	orr	x0, x9, x0
               	and	x2, x2, #0xffffffff00000000
               	orr	x9, x2, x0
               	and	x2, x5, #0x1fff
               	and	x5, x7, #0xffffffffff0007ff
               	lsl	x2, x2, #11
               	orr	x5, x5, x2
               	and	x7, x8, #0xffffffff00000000
               	orr	x5, x7, x5
               	and	x0, x0, #0xffffffffff0007ff
               	orr	x0, x0, x2
               	and	x2, x9, #0xffffffff00000000
               	orr	x7, x2, x0
               	ldr	x0, [x4, x1, lsl #3]
               	and	x5, x5, #0xffffff
               	lsl	x2, x0, #24
               	orr	x0, x5, x2
               	asr	x2, x2, #24
               	and	x5, x7, #0xffffff
               	orr	x2, x5, x2, lsl #24
               	sbfx	x5, x2, #0, #11
               	mul	x5, x5, x3
               	asr	x5, x5, #32
               	add	x5, x5, x5, lsr #63
               	and	x5, x5, #0x7ff
               	and	x7, x2, #0xfffffffffffff800
               	orr	x5, x7, x5
               	and	x7, x2, #0xffffffff00000000
               	mov	w2, w5
               	orr	x8, x7, x2
               	sbfx	x7, x0, #0, #11
               	ldrsw	x9, [sp, #0x98]
               	sdiv	x7, x7, x9
               	and	x7, x7, #0x7ff
               	and	x9, x0, #0xfffffffffffff800
               	orr	x7, x9, x7
               	and	x9, x0, #0xffffffff00000000
               	mov	w0, w7
               	orr	x9, x9, x0
               	ubfx	x2, x2, #11, #13
               	mul	x2, x2, x3
               	lsr	x2, x2, #32
               	and	x5, x5, #0xffffffffff0007ff
               	orr	x2, x5, x2, lsl #11
               	and	x5, x8, #0xffffffff00000000
               	mov	w2, w2
               	orr	x2, x5, x2
               	ubfx	x0, x0, #11, #13
               	ldrsw	x5, [sp, #0x98]
               	sdiv	x0, x0, x5
               	and	x0, x0, #0x1fff
               	and	x5, x7, #0xffffffffff0007ff
               	orr	x0, x5, x0, lsl #11
               	and	x5, x9, #0xffffffff00000000
               	mov	w0, w0
               	orr	x5, x5, x0
               	asr	x0, x2, #24
               	smulh	x0, x0, x6
               	add	x0, x0, x0, lsr #63
               	and	x2, x2, #0xffffff
               	orr	x0, x2, x0, lsl #24
               	asr	x2, x5, #24
               	ldrsw	x7, [sp, #0x98]
               	sdiv	x2, x2, x7
               	and	x5, x5, #0xffffff
               	orr	x2, x5, x2, lsl #24
               	sbfx	x5, x0, #0, #11
               	sbfx	x7, x2, #0, #11
               	cmp	w5, w7
               	b.ne	<addr>
               	mov	w5, w0
               	ubfx	x5, x5, #11, #13
               	mov	w7, w2
               	ubfx	x7, x7, #11, #13
               	cmp	w5, w7
               	b.ne	<addr>
               	asr	x5, x0, #24
               	asr	x7, x2, #24
               	cmp	x5, x7
               	b.ne	<addr>
               	ldr	x5, [x4, x1, lsl #3]
               	and	x7, x5, #0x7ff
               	and	x8, x2, #0xfffffffffffff800
               	orr	x7, x8, x7
               	and	x2, x2, #0xffffffff00000000
               	orr	x8, x2, x7
               	ubfx	x2, x5, #0, #11
               	and	x9, x0, #0xfffffffffffff800
               	orr	x2, x9, x2
               	and	x0, x0, #0xffffffff00000000
               	orr	x9, x0, x2
               	and	x0, x5, #0x1fff
               	and	x5, x7, #0xffffffffff0007ff
               	lsl	x0, x0, #11
               	orr	x5, x5, x0
               	and	x7, x8, #0xffffffff00000000
               	orr	x5, x7, x5
               	and	x2, x2, #0xffffffffff0007ff
               	orr	x0, x2, x0
               	and	x2, x9, #0xffffffff00000000
               	orr	x7, x2, x0
               	ldr	x0, [x4, x1, lsl #3]
               	and	x5, x5, #0xffffff
               	lsl	x2, x0, #24
               	orr	x0, x5, x2
               	asr	x2, x2, #24
               	and	x5, x7, #0xffffff
               	orr	x2, x5, x2, lsl #24
               	sbfx	x5, x2, #0, #11
               	mul	x7, x5, x3
               	asr	x7, x7, #32
               	add	x7, x7, x7, lsr #63
               	add	x7, x7, x7, lsl #1
               	sub	x5, x5, x7
               	and	x5, x5, #0x7ff
               	and	x7, x2, #0xfffffffffffff800
               	orr	x5, x7, x5
               	and	x7, x2, #0xffffffff00000000
               	mov	w2, w5
               	orr	x8, x7, x2
               	sbfx	x7, x0, #0, #11
               	ldrsw	x9, [sp, #0x98]
               	sdiv	x17, x7, x9
               	msub	x7, x17, x9, x7
               	and	x7, x7, #0x7ff
               	and	x9, x0, #0xfffffffffffff800
               	orr	x7, x9, x7
               	and	x9, x0, #0xffffffff00000000
               	mov	w0, w7
               	orr	x9, x9, x0
               	ubfx	x2, x2, #11, #13
               	mul	x10, x2, x3
               	lsr	x10, x10, #32
               	add	x10, x10, x10, lsl #1
               	sub	x2, x2, x10
               	and	x5, x5, #0xffffffffff0007ff
               	orr	x2, x5, x2, lsl #11
               	and	x5, x8, #0xffffffff00000000
               	mov	w2, w2
               	orr	x2, x5, x2
               	ubfx	x0, x0, #11, #13
               	ldrsw	x5, [sp, #0x98]
               	sdiv	x17, x0, x5
               	msub	x0, x17, x5, x0
               	and	x5, x7, #0xffffffffff0007ff
               	orr	x0, x5, x0, lsl #11
               	and	x5, x9, #0xffffffff00000000
               	mov	w0, w0
               	orr	x0, x5, x0
               	asr	x5, x2, #24
               	smulh	x7, x5, x6
               	add	x7, x7, x7, lsr #63
               	add	x7, x7, x7, lsl #1
               	sub	x5, x5, x7
               	and	x2, x2, #0xffffff
               	orr	x2, x2, x5, lsl #24
               	asr	x5, x0, #24
               	ldrsw	x7, [sp, #0x98]
               	sdiv	x17, x5, x7
               	msub	x5, x17, x7, x5
               	and	x0, x0, #0xffffff
               	orr	x0, x0, x5, lsl #24
               	sbfx	x5, x2, #0, #11
               	sbfx	x7, x0, #0, #11
               	cmp	w5, w7
               	b.ne	<addr>
               	mov	w5, w2
               	ubfx	x5, x5, #11, #13
               	mov	w7, w0
               	ubfx	x7, x7, #11, #13
               	cmp	w5, w7
               	b.ne	<addr>
               	asr	x5, x2, #24
               	asr	x7, x0, #24
               	cmp	x5, x7
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x18
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0xa0]
               	ldr	x20, [sp], #0xb0
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	add	x0, x0, #0x64
               	b	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0xe0]
               	b	<addr>
