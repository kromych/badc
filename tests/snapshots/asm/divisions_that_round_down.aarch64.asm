
divisions_that_round_down.aarch64:	file format elf64-littleaarch64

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

<div_i1>:
               	ret

<mod_i1>:
               	mov	x0, #0x0                // =0
               	ret

<pos_i1>:
               	mov	x0, #0x0                // =0
               	ret

<div_i2>:
               	sxtw	x0, w0
               	lsr	x1, x0, #63
               	add	x0, x0, x1
               	asr	x2, x0, #1
               	and	x0, x0, #0x1
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x0, lt
               	sub	x0, x2, x0
               	ret

<mod_i2>:
               	sxtw	x0, w0
               	lsr	x1, x0, #63
               	add	x0, x0, x1
               	and	x0, x0, #0x1
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0x2
               	add	x0, x0, x1
               	ret

<pos_i2>:
               	sxtw	x0, w0
               	lsr	x1, x0, #63
               	add	x0, x0, x1
               	and	x0, x0, #0x1
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	mov	x16, #0x1               // =1
               	csel	x0, x16, x0, lt
               	ret

<div_i8>:
               	sxtw	x0, w0
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	asr	x2, x0, #3
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x0, lt
               	sub	x0, x2, x0
               	ret

<mod_i8>:
               	sxtw	x0, w0
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0x8
               	add	x0, x0, x1
               	ret

<pos_i8>:
               	sxtw	x0, w0
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	add	x1, x0, #0x8
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_i10>:
               	sxtw	x0, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #34
               	add	x1, x1, x1, lsr #63
               	mov	x2, #0xa                // =10
               	msub	x0, x1, x2, x0
               	cmp	w0, #0x0
               	cset	x0, lt
               	sub	x0, x1, x0
               	ret

<mod_i10>:
               	sxtw	x0, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #34
               	add	x1, x1, x1, lsr #63
               	mov	x2, #0xa                // =10
               	msub	x0, x1, x2, x0
               	cmp	w0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	mov	x17, #0xa               // =10
               	and	x1, x1, x17
               	add	x0, x0, x1
               	ret

<pos_i10>:
               	sxtw	x0, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #34
               	add	x1, x1, x1, lsr #63
               	mov	x2, #0xa                // =10
               	msub	x0, x1, x2, x0
               	add	x1, x0, #0xa
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_i30>:
               	sxtw	x0, w0
               	lsr	x1, x0, #34
               	add	x0, x0, x1
               	asr	x2, x0, #30
               	and	x0, x0, #0x3fffffff
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x0, lt
               	sub	x0, x2, x0
               	ret

<mod_i30>:
               	sxtw	x0, w0
               	lsr	x1, x0, #34
               	add	x0, x0, x1
               	and	x0, x0, #0x3fffffff
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0x40000000
               	add	x0, x0, x1
               	ret

<pos_i30>:
               	sxtw	x0, w0
               	lsr	x1, x0, #34
               	add	x0, x0, x1
               	and	x0, x0, #0x3fffffff
               	sub	x0, x0, x1
               	mov	x17, #0x40000000        // =1073741824
               	add	x1, x0, x17
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_im8>:
               	sxtw	x0, w0
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	asr	x2, x0, #3
               	neg	x2, x2
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, ne
               	eor	x0, x0, #0xfffffffffffffff8
               	cmp	w0, #0x0
               	cset	x0, lt
               	and	x0, x1, x0
               	sub	x0, x2, x0
               	ret

<mod_im8>:
               	sxtw	x0, w0
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, ne
               	eor	x2, x0, #0xfffffffffffffff8
               	cmp	w2, #0x0
               	cset	x2, lt
               	and	x1, x1, x2
               	neg	x1, x1
               	and	x1, x1, #0xfffffffffffffff8
               	add	x0, x0, x1
               	ret

<pos_im8>:
               	sxtw	x0, w0
               	lsr	x1, x0, #61
               	add	x0, x0, x1
               	and	x0, x0, #0x7
               	sub	x0, x0, x1
               	sub	x1, x0, #0x8
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_im10>:
               	sxtw	x0, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #34
               	add	x1, x1, x1, lsr #63
               	neg	x1, x1
               	mov	x2, #-0xa               // =-10
               	msub	x0, x1, x2, x0
               	cmp	w0, #0x0
               	cset	x2, ne
               	mov	x17, #-0xa              // =-10
               	eor	x0, x0, x17
               	cmp	w0, #0x0
               	cset	x0, lt
               	and	x0, x2, x0
               	sub	x0, x1, x0
               	ret

<mod_im10>:
               	sxtw	x0, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #34
               	add	x1, x1, x1, lsr #63
               	neg	x1, x1
               	mov	x2, #-0xa               // =-10
               	msub	x0, x1, x2, x0
               	cmp	w0, #0x0
               	cset	x1, ne
               	mov	x17, #-0xa              // =-10
               	eor	x2, x0, x17
               	cmp	w2, #0x0
               	cset	x2, lt
               	and	x1, x1, x2
               	neg	x1, x1
               	mov	x17, #-0xa              // =-10
               	and	x1, x1, x17
               	add	x0, x0, x1
               	ret

<pos_im10>:
               	sxtw	x0, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x1, x0, x17
               	asr	x1, x1, #34
               	add	x1, x1, x1, lsr #63
               	neg	x1, x1
               	mov	x2, #-0xa               // =-10
               	msub	x0, x1, x2, x0
               	sub	x1, x0, #0xa
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_l2>:
               	lsr	x1, x0, #63
               	add	x0, x0, x1
               	asr	x2, x0, #1
               	and	x0, x0, #0x1
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x0, lt
               	sub	x0, x2, x0
               	ret

<mod_l2>:
               	lsr	x1, x0, #63
               	add	x0, x0, x1
               	and	x0, x0, #0x1
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0x2
               	add	x0, x0, x1
               	ret

<pos_l2>:
               	lsr	x1, x0, #63
               	add	x0, x0, x1
               	and	x0, x0, #0x1
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	mov	x16, #0x1               // =1
               	csel	x0, x16, x0, lt
               	ret

<div_l4096>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #52
               	add	x0, x0, x1
               	asr	x2, x0, #12
               	and	x0, x0, #0xfff
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x0, lt
               	sub	x0, x2, x0
               	ret

<mod_l4096>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #52
               	add	x0, x0, x1
               	and	x0, x0, #0xfff
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0x1000
               	add	x0, x0, x1
               	ret

<pos_l4096>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #52
               	add	x0, x0, x1
               	and	x0, x0, #0xfff
               	sub	x0, x0, x1
               	add	x1, x0, #0x1, lsl #12   // =0x1000
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_l62>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #2
               	add	x0, x0, x1
               	asr	x2, x0, #62
               	and	x0, x0, #0x3fffffffffffffff
               	sub	x0, x0, x1
               	cmp	x0, #0x0
               	cset	x0, lt
               	sub	x0, x2, x0
               	ret

<mod_l62>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #2
               	add	x0, x0, x1
               	and	x0, x0, #0x3fffffffffffffff
               	sub	x0, x0, x1
               	cmp	x0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	and	x1, x1, #0x4000000000000000
               	add	x0, x0, x1
               	ret

<pos_l62>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #2
               	add	x0, x0, x1
               	and	x0, x0, #0x3fffffffffffffff
               	sub	x0, x0, x1
               	mov	x17, #0x4000000000000000 // =4611686018427387904
               	add	x1, x0, x17
               	cmp	x0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_l1000>:
               	mov	x1, #0xf7cf             // =63439
               	movk	x1, #0xe353, lsl #16
               	movk	x1, #0x9ba5, lsl #32
               	movk	x1, #0x20c4, lsl #48
               	smulh	x1, x0, x1
               	asr	x1, x1, #7
               	add	x1, x1, x1, lsr #63
               	mov	x2, #0x3e8              // =1000
               	msub	x0, x1, x2, x0
               	cmp	w0, #0x0
               	cset	x0, lt
               	sub	x0, x1, x0
               	ret

<mod_l1000>:
               	mov	x1, #0xf7cf             // =63439
               	movk	x1, #0xe353, lsl #16
               	movk	x1, #0x9ba5, lsl #32
               	movk	x1, #0x20c4, lsl #48
               	smulh	x1, x0, x1
               	asr	x1, x1, #7
               	add	x1, x1, x1, lsr #63
               	mov	x2, #0x3e8              // =1000
               	msub	x0, x1, x2, x0
               	cmp	w0, #0x0
               	cset	x1, lt
               	neg	x1, x1
               	mov	x17, #0x3e8             // =1000
               	and	x1, x1, x17
               	add	x0, x0, x1
               	ret

<pos_l1000>:
               	mov	x1, #0xf7cf             // =63439
               	movk	x1, #0xe353, lsl #16
               	movk	x1, #0x9ba5, lsl #32
               	movk	x1, #0x20c4, lsl #48
               	smulh	x1, x0, x1
               	asr	x1, x1, #7
               	add	x1, x1, x1, lsr #63
               	mov	x2, #0x3e8              // =1000
               	msub	x0, x1, x2, x0
               	add	x1, x0, #0x3e8
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<div_lm16>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #60
               	add	x0, x0, x1
               	asr	x2, x0, #4
               	neg	x2, x2
               	and	x0, x0, #0xf
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, ne
               	eor	x0, x0, #0xfffffffffffffff0
               	cmp	w0, #0x0
               	cset	x0, lt
               	and	x0, x1, x0
               	sub	x0, x2, x0
               	ret

<mod_lm16>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #60
               	add	x0, x0, x1
               	and	x0, x0, #0xf
               	sub	x0, x0, x1
               	cmp	w0, #0x0
               	cset	x1, ne
               	eor	x2, x0, #0xfffffffffffffff0
               	cmp	w2, #0x0
               	cset	x2, lt
               	and	x1, x1, x2
               	neg	x1, x1
               	and	x1, x1, #0xfffffffffffffff0
               	add	x0, x0, x1
               	ret

<pos_lm16>:
               	asr	x1, x0, #63
               	lsr	x1, x1, #60
               	add	x0, x0, x1
               	and	x0, x0, #0xf
               	sub	x0, x0, x1
               	sub	x1, x0, #0x10
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x40]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x29, x30, [sp, #0x30]
               	add	x29, sp, #0x30
               	mov	x22, #0x0               // =0
               	mov	x21, #-0x2d             // =-45
               	b	<addr>
               	add	x0, x22, x0
               	add	x22, x25, x0
               	add	x21, x21, #0x1
               	cmp	w21, #0x35
               	b.ge	<addr>
               	cmp	w21, #0x2d
               	b.ge	<addr>
               	mov	x20, x21
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x23, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x4, w0
               	cmp	w23, w20
               	b.ne	<addr>
               	cbnz	w24, <addr>
               	cbnz	w4, <addr>
               	mov	x23, #0x0               // =0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x25, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x4, w0
               	lsr	x0, x20, #63
               	add	x2, x20, x0
               	and	x1, x2, #0x1
               	sub	x1, x1, x0
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	asr	x2, x2, #1
               	sub	x2, x2, x3
               	cmp	w24, w2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0x2               // =2
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	w25, w2
               	b.ne	<addr>
               	cmp	w1, #0x0
               	mov	x16, #0x1               // =1
               	csel	x1, x16, x1, lt
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x25, x23, x0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x23, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x4, w0
               	lsr	x0, x20, #61
               	add	x2, x20, x0
               	and	x1, x2, #0x7
               	sub	x1, x1, x0
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	asr	x2, x2, #3
               	sub	x2, x2, x3
               	cmp	w23, w2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0x8               // =8
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	w24, w2
               	b.ne	<addr>
               	add	x2, x1, #0x8
               	cmp	w1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x25, x25, x0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x23, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x4, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x0, x20, x17
               	asr	x0, x0, #34
               	add	x2, x0, x0, lsr #63
               	mov	x0, #0xa                // =10
               	msub	x1, x2, x0, x20
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	sub	x2, x2, x3
               	cmp	w23, w2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0xa               // =10
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	w24, w2
               	b.ne	<addr>
               	add	x2, x1, #0xa
               	cmp	w1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x25, x25, x0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x23, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x4, w0
               	lsr	x0, x20, #34
               	add	x2, x20, x0
               	and	x1, x2, #0x3fffffff
               	sub	x1, x1, x0
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	asr	x2, x2, #30
               	sub	x2, x2, x3
               	cmp	w23, w2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0x40000000        // =1073741824
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	w24, w2
               	b.ne	<addr>
               	mov	x17, #0x40000000        // =1073741824
               	add	x2, x1, x17
               	cmp	w1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	w4, w1
               	b.ne	<addr>
               	add	x0, x25, x0
               	add	x25, x22, x0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x23, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x4, w0
               	lsr	x0, x20, #61
               	add	x1, x20, x0
               	and	x2, x1, #0x7
               	sub	x0, x2, x0
               	mov	x22, #0x0               // =0
               	cmp	w0, #0x0
               	cset	x2, lt
               	cmp	w2, #0x1
               	cset	x2, ne
               	cmp	w0, #0x0
               	csel	x2, x2, x22, ne
               	asr	x1, x1, #3
               	neg	x1, x1
               	sub	x1, x1, x2
               	cmp	w23, w1
               	b.ne	<addr>
               	cmp	x2, #0x0
               	mov	x16, #-0x8              // =-8
               	csel	x1, x16, x22, ne
               	add	x1, x0, x1
               	cmp	w24, w1
               	b.ne	<addr>
               	sub	x1, x0, #0x8
               	cmp	w0, #0x0
               	csel	x0, x1, x0, lt
               	cmp	w4, w0
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x23, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x24, w0
               	mov	x0, x20
               	bl	<addr>
               	sxtw	x4, w0
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x6666, lsl #16
               	mul	x0, x20, x17
               	asr	x0, x0, #34
               	add	x1, x0, x0, lsr #63
               	mov	x0, #0x0                // =0
               	neg	x2, x1
               	mov	x1, #-0xa               // =-10
               	msub	x1, x2, x1, x20
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w3, #0x1
               	cset	x3, ne
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	sub	x2, x2, x3
               	cmp	w23, w2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #-0xa              // =-10
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	w24, w2
               	b.ne	<addr>
               	sub	x2, x1, #0xa
               	cmp	w1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	w4, w1
               	b.eq	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x22, #0x1               // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x25
               	mov	x2, x24
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x23, #0x1               // =1
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	sub	x1, x21, #0x2d
               	ldrsw	x20, [x0, x1, lsl #2]
               	b	<addr>
               	mov	x21, #-0x2d             // =-45
               	b	<addr>
               	add	x0, x25, x0
               	add	x22, x22, x0
               	add	x21, x21, #0x1
               	cmp	w21, #0x36
               	b.ge	<addr>
               	cmp	w21, #0x2d
               	b.ge	<addr>
               	mov	x17, #0x3e5             // =997
               	mul	x20, x21, x17
               	mov	x0, x20
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x25, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x4, x0
               	lsr	x0, x20, #63
               	add	x1, x20, x0
               	and	x2, x1, #0x1
               	sub	x0, x2, x0
               	mov	x23, #0x0               // =0
               	cmp	w0, #0x0
               	cset	x2, lt
               	cmp	w0, #0x0
               	csel	x2, x2, x23, ne
               	asr	x1, x1, #1
               	sub	x1, x1, x2
               	cmp	x24, x1
               	b.ne	<addr>
               	cmp	x2, #0x0
               	mov	x16, #0x2               // =2
               	csel	x1, x16, x23, ne
               	add	x1, x0, x1
               	cmp	x25, x1
               	b.ne	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0x1               // =1
               	csel	x0, x16, x0, lt
               	cmp	x4, x0
               	b.ne	<addr>
               	mov	x0, x20
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x25, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x4, x0
               	asr	x0, x20, #63
               	lsr	x0, x0, #52
               	add	x2, x20, x0
               	and	x1, x2, #0xfff
               	sub	x1, x1, x0
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	asr	x2, x2, #12
               	sub	x2, x2, x3
               	cmp	x24, x2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0x1000            // =4096
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	x25, x2
               	b.ne	<addr>
               	add	x2, x1, #0x1, lsl #12   // =0x1000
               	cmp	w1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	x4, x1
               	b.ne	<addr>
               	add	x25, x23, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x23, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x4, x0
               	asr	x0, x20, #63
               	lsr	x0, x0, #2
               	add	x2, x20, x0
               	and	x1, x2, #0x3fffffffffffffff
               	sub	x1, x1, x0
               	mov	x0, #0x0                // =0
               	cmp	x1, #0x0
               	cset	x3, lt
               	cmp	x1, #0x0
               	csel	x3, x3, x0, ne
               	asr	x2, x2, #62
               	sub	x2, x2, x3
               	cmp	x23, x2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0x4000000000000000 // =4611686018427387904
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	x24, x2
               	b.ne	<addr>
               	mov	x17, #0x4000000000000000 // =4611686018427387904
               	add	x2, x1, x17
               	cmp	x1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	x4, x1
               	b.ne	<addr>
               	add	x25, x25, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x23, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x4, x0
               	mov	x0, #0xf7cf             // =63439
               	movk	x0, #0xe353, lsl #16
               	movk	x0, #0x9ba5, lsl #32
               	movk	x0, #0x20c4, lsl #48
               	smulh	x0, x20, x0
               	asr	x0, x0, #7
               	add	x2, x0, x0, lsr #63
               	mov	x0, #0x3e8              // =1000
               	msub	x1, x2, x0, x20
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	sub	x2, x2, x3
               	cmp	x23, x2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #0x3e8             // =1000
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	x24, x2
               	b.ne	<addr>
               	add	x2, x1, #0x3e8
               	cmp	w1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	x4, x1
               	b.ne	<addr>
               	add	x25, x25, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x23, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x24, x0
               	mov	x0, x20
               	bl	<addr>
               	mov	x4, x0
               	asr	x0, x20, #63
               	lsr	x0, x0, #60
               	add	x2, x20, x0
               	and	x1, x2, #0xf
               	sub	x1, x1, x0
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x0
               	cset	x3, lt
               	cmp	w3, #0x1
               	cset	x3, ne
               	cmp	w1, #0x0
               	csel	x3, x3, x0, ne
               	asr	x2, x2, #4
               	neg	x2, x2
               	sub	x2, x2, x3
               	cmp	x23, x2
               	b.ne	<addr>
               	cmp	x3, #0x0
               	mov	x16, #-0x10             // =-16
               	csel	x2, x16, x0, ne
               	add	x2, x1, x2
               	cmp	x24, x2
               	b.ne	<addr>
               	sub	x2, x1, #0x10
               	cmp	w1, #0x0
               	csel	x1, x2, x1, lt
               	cmp	x4, x1
               	b.eq	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x24
               	mov	x2, x23
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x25
               	mov	x2, x24
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
               	mov	x1, x20
               	mov	x3, x25
               	mov	x2, x24
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x23, #0x1               // =1
               	b	<addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	sub	x1, x21, #0x2d
               	ldr	x20, [x0, x1, lsl #3]
               	b	<addr>
               	cmp	w22, #0x0
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x40
               	ret
