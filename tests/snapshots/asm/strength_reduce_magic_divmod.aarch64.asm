
strength_reduce_magic_divmod.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x1b0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	str	x1, [x0]
               	mov	x2, #0x1                // =1
               	str	x2, [x0, #0x8]
               	mov	x2, #-0x1               // =-1
               	str	x2, [x0, #0x10]
               	mov	x2, #0x2                // =2
               	str	x2, [x0, #0x18]
               	mov	x2, #-0x2               // =-2
               	str	x2, [x0, #0x20]
               	mov	x2, #0x7fffffff         // =2147483647
               	str	x2, [x0, #0x28]
               	mov	x2, #-0x80000000        // =-2147483648
               	str	x2, [x0, #0x30]
               	mov	x2, #0x7fffffffffffffff // =9223372036854775807
               	str	x2, [x0, #0x38]
               	mov	x2, #-0x8000000000000000 // =-9223372036854775808
               	str	x2, [x0, #0x40]
               	mov	x2, #0xca07             // =51719
               	movk	x2, #0x3b9a, lsl #16
               	str	x2, [x0, #0x48]
               	mov	x2, #-0xca07            // =-51719
               	movk	x2, #0xc465, lsl #16
               	str	x2, [x0, #0x50]
               	mov	x2, #0xffffffff         // =4294967295
               	str	x2, [x0, #0x58]
               	mov	x2, #0xbc00             // =48128
               	movk	x2, #0xbf46, lsl #16
               	movk	x2, #0xee21, lsl #32
               	movk	x2, #0x2cea, lsl #48
               	str	x2, [x0, #0x60]
               	mov	x2, #0x8d4f             // =36175
               	movk	x2, #0x1a1a, lsl #16
               	movk	x2, #0x754d, lsl #32
               	movk	x2, #0xaa80, lsl #48
               	str	x2, [x0, #0x68]
               	mov	x2, #0x8932             // =35122
               	movk	x2, #0x6d27, lsl #16
               	movk	x2, #0x904a, lsl #32
               	movk	x2, #0xb3c4, lsl #48
               	str	x2, [x0, #0x70]
               	mov	x2, #0x6d19             // =27929
               	movk	x2, #0x7684, lsl #16
               	movk	x2, #0xcf42, lsl #32
               	movk	x2, #0xbc69, lsl #48
               	str	x2, [x0, #0x78]
               	mov	x2, #0x15b4             // =5556
               	movk	x2, #0x6a5b, lsl #16
               	movk	x2, #0x2fd5, lsl #32
               	movk	x2, #0x377b, lsl #48
               	str	x2, [x0, #0x80]
               	mov	x2, #0x9df3             // =40435
               	movk	x2, #0xeaf2, lsl #16
               	movk	x2, #0x15de, lsl #32
               	movk	x2, #0x64d8, lsl #48
               	str	x2, [x0, #0x88]
               	mov	x2, #0xd206             // =53766
               	movk	x2, #0xb2d7, lsl #16
               	movk	x2, #0x100d, lsl #32
               	movk	x2, #0xf66e, lsl #48
               	str	x2, [x0, #0x90]
               	mov	x2, #0x665d             // =26205
               	movk	x2, #0x7e06, lsl #16
               	movk	x2, #0xe6a5, lsl #32
               	movk	x2, #0x1069, lsl #48
               	str	x2, [x0, #0x98]
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	x2, [x0, x1, lsl #3]
               	str	x2, [x3, x1, lsl #3]
               	ldr	x2, [x0, x1, lsl #3]
               	str	w2, [x4, x1, lsl #2]
               	ldr	x2, [x0, x1, lsl #3]
               	str	w2, [x5, x1, lsl #2]
               	add	x2, x1, #0x1
               	ldr	x6, [x0, x2, lsl #3]
               	str	x6, [x3, x2, lsl #3]
               	ldr	x6, [x0, x2, lsl #3]
               	str	w6, [x4, x2, lsl #2]
               	ldr	x6, [x0, x2, lsl #3]
               	str	w6, [x5, x2, lsl #2]
               	add	x2, x1, #0x2
               	ldr	x6, [x0, x2, lsl #3]
               	str	x6, [x3, x2, lsl #3]
               	ldr	x6, [x0, x2, lsl #3]
               	str	w6, [x4, x2, lsl #2]
               	ldr	x6, [x0, x2, lsl #3]
               	str	w6, [x5, x2, lsl #2]
               	add	x2, x1, #0x3
               	ldr	x6, [x0, x2, lsl #3]
               	str	x6, [x3, x2, lsl #3]
               	ldr	x6, [x0, x2, lsl #3]
               	str	w6, [x4, x2, lsl #2]
               	ldr	x6, [x0, x2, lsl #3]
               	str	w6, [x5, x2, lsl #2]
               	add	x1, x1, #0x4
               	cmp	w1, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x8]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	ldrsw	x3, [sp, #0x8]
               	sdiv	w3, w1, w3
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x2, x2, x2, lsl #1
               	sub	x2, x1, x2
               	ldrsw	x3, [sp, #0x8]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x6667             // =26215
               	movk	x3, #0x6666, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x5                // =5
               	str	w1, [sp, #0x10]
               	ldrsw	x1, [x4, x0, lsl #2]
               	mul	x2, x1, x3
               	asr	x2, x2, #33
               	add	x2, x2, x2, lsr #63
               	ldrsw	x5, [sp, #0x10]
               	sdiv	w5, w1, w5
               	cmp	w2, w5
               	b.ne	<addr>
               	add	x2, x2, x2, lsl #2
               	sub	x2, x1, x2
               	ldrsw	x5, [sp, #0x10]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x6                // =6
               	mov	x4, #0xaaab             // =43691
               	movk	x4, #0x2aaa, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x6                // =6
               	str	w1, [sp, #0x18]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	ldrsw	x6, [sp, #0x18]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x18]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0x20]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	ldrsw	x6, [sp, #0x20]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x20]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xa                // =10
               	str	w1, [sp, #0x28]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	ldrsw	x6, [sp, #0x28]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x28]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x64               // =100
               	mov	x4, #0x851f             // =34079
               	movk	x4, #0x51eb, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x64               // =100
               	str	w1, [sp, #0x30]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #37
               	add	x2, x2, x2, lsr #63
               	ldrsw	x6, [sp, #0x30]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x30]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x3e8              // =1000
               	mov	x4, #0x4dd3             // =19923
               	movk	x4, #0x1062, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x3e8              // =1000
               	str	w1, [sp, #0x38]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #38
               	add	x2, x2, x2, lsr #63
               	ldrsw	x6, [sp, #0x38]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x38]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xffff             // =65535
               	mov	x4, #0x8001             // =32769
               	movk	x4, #0x8000, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xffff             // =65535
               	str	w1, [sp, #0x40]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #47
               	add	x2, x2, x2, lsr #63
               	ldrsw	x6, [sp, #0x40]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x40]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x1                // =1
               	movk	x3, #0x1, lsl #16
               	mov	x4, #0x8001             // =32769
               	movk	x4, #0x7fff, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	w3, [sp, #0x48]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #47
               	add	x2, x2, x2, lsr #63
               	ldrsw	x6, [sp, #0x48]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	add	x2, x2, x2, lsl #16
               	sub	x2, x1, x2
               	ldrsw	x6, [sp, #0x48]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7fffffff         // =2147483647
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x7fffffff         // =2147483647
               	str	w1, [sp, #0x50]
               	ldrsw	x1, [x4, x0, lsl #2]
               	add	x2, x1, x1, lsl #30
               	asr	x2, x2, #61
               	add	x2, x2, x2, lsr #63
               	ldrsw	x5, [sp, #0x50]
               	sdiv	w5, w1, w5
               	cmp	w2, w5
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x5, [sp, #0x50]
               	sdiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x3               // =-3
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x3               // =-3
               	str	w1, [sp, #0x58]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #32
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	ldrsw	x6, [sp, #0x58]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x58]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x7               // =-7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x7               // =-7
               	str	w1, [sp, #0x60]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #34
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	ldrsw	x6, [sp, #0x60]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x60]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x64              // =-100
               	mov	x4, #0x851f             // =34079
               	movk	x4, #0x51eb, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x64              // =-100
               	str	w1, [sp, #0x68]
               	ldrsw	x1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	asr	x2, x2, #37
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	ldrsw	x6, [sp, #0x68]
               	sdiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldrsw	x6, [sp, #0x68]
               	sdiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x80000000        // =-2147483648
               	str	w1, [sp, #0x70]
               	ldrsw	x1, [x4, x0, lsl #2]
               	lsr	x2, x1, #33
               	add	x3, x1, x2
               	asr	x5, x3, #31
               	neg	x5, x5
               	ldrsw	x6, [sp, #0x70]
               	sdiv	w6, w1, w6
               	cmp	w5, w6
               	b.ne	<addr>
               	and	x3, x3, #0x7fffffff
               	sub	x2, x3, x2
               	ldrsw	x3, [sp, #0x70]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x78]
               	ldrsw	x1, [x2, x0, lsl #2]
               	ldrsw	x3, [sp, #0x78]
               	sdiv	w3, w1, w3
               	cmp	w1, w3
               	b.ne	<addr>
               	ldrsw	x3, [sp, #0x78]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x8                // =8
               	str	w1, [sp, #0x80]
               	ldrsw	x1, [x4, x0, lsl #2]
               	lsr	x2, x1, #61
               	add	x3, x1, x2
               	asr	x5, x3, #3
               	ldrsw	x6, [sp, #0x80]
               	sdiv	w6, w1, w6
               	cmp	w5, w6
               	b.ne	<addr>
               	and	x3, x3, #0x7
               	sub	x2, x3, x2
               	ldrsw	x3, [sp, #0x80]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x8               // =-8
               	str	w1, [sp, #0x88]
               	ldrsw	x1, [x4, x0, lsl #2]
               	lsr	x2, x1, #61
               	add	x3, x1, x2
               	asr	x5, x3, #3
               	neg	x5, x5
               	ldrsw	x6, [sp, #0x88]
               	sdiv	w6, w1, w6
               	cmp	w5, w6
               	b.ne	<addr>
               	and	x3, x3, #0x7
               	sub	x2, x3, x2
               	ldrsw	x3, [sp, #0x88]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x40000000         // =1073741824
               	str	w1, [sp, #0x90]
               	ldrsw	x1, [x4, x0, lsl #2]
               	lsr	x2, x1, #34
               	add	x3, x1, x2
               	asr	x5, x3, #30
               	ldrsw	x6, [sp, #0x90]
               	sdiv	w6, w1, w6
               	cmp	w5, w6
               	b.ne	<addr>
               	and	x3, x3, #0x3fffffff
               	sub	x2, x3, x2
               	ldrsw	x3, [sp, #0x90]
               	sdiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xaaab             // =43691
               	movk	x3, #0xaaaa, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x3                // =3
               	str	w1, [sp, #0x98]
               	ldr	w1, [x4, x0, lsl #2]
               	mul	x2, x1, x3
               	lsr	x2, x2, #33
               	ldr	w5, [sp, #0x98]
               	udiv	w5, w1, w5
               	cmp	w2, w5
               	b.ne	<addr>
               	add	x2, x2, x2, lsl #1
               	sub	x2, x1, x2
               	ldr	w5, [sp, #0x98]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	w1, [sp, #0xa0]
               	ldr	w1, [x5, x0, lsl #2]
               	mul	x2, x1, x4
               	lsr	x2, x2, #32
               	sub	x6, x1, x2
               	add	x2, x2, x6, lsr #1
               	lsr	x2, x2, #2
               	ldr	w6, [sp, #0xa0]
               	udiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	w6, [sp, #0xa0]
               	udiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xa                // =10
               	str	w1, [sp, #0xa8]
               	ldr	w1, [x5, x0, lsl #2]
               	lsr	x2, x1, #1
               	mul	x2, x2, x4
               	lsr	x2, x2, #33
               	ldr	w6, [sp, #0xa8]
               	udiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	w6, [sp, #0xa8]
               	udiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xe                // =14
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xe                // =14
               	str	w1, [sp, #0xb0]
               	ldr	w1, [x5, x0, lsl #2]
               	lsr	x2, x1, #1
               	mul	x2, x2, x4
               	lsr	x2, x2, #34
               	ldr	w6, [sp, #0xb0]
               	udiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	w6, [sp, #0xb0]
               	udiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x64               // =100
               	mov	x4, #0x70a4             // =28836
               	movk	x4, #0xa3d, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x64               // =100
               	str	w1, [sp, #0xb8]
               	ldr	w1, [x5, x0, lsl #2]
               	lsr	x2, x1, #2
               	mul	x2, x2, x4
               	lsr	x2, x2, #32
               	ldr	w6, [sp, #0xb8]
               	udiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	w6, [sp, #0xb8]
               	udiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x3e8              // =1000
               	mov	x4, #0x4dd3             // =19923
               	movk	x4, #0x1062, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x3e8              // =1000
               	str	w1, [sp, #0xc0]
               	ldr	w1, [x5, x0, lsl #2]
               	lsr	x2, x1, #3
               	mul	x2, x2, x4
               	lsr	x2, x2, #35
               	ldr	w6, [sp, #0xc0]
               	udiv	w6, w1, w6
               	cmp	w2, w6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	w6, [sp, #0xc0]
               	udiv	w17, w1, w6
               	msub	w1, w17, w6, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7fffffff         // =2147483647
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x7fffffff         // =2147483647
               	str	w1, [sp, #0xc8]
               	ldr	w1, [x4, x0, lsl #2]
               	add	x2, x1, x1, lsl #1
               	lsr	x2, x2, #32
               	sub	x5, x1, x2
               	add	x2, x2, x5, lsr #1
               	lsr	x2, x2, #30
               	ldr	w5, [sp, #0xc8]
               	udiv	w5, w1, w5
               	cmp	w2, w5
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	w5, [sp, #0xc8]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x2, #0x1                // =1
               	movk	x2, #0x8000, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0xd0]
               	ldr	w1, [x4, x0, lsl #2]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0xd0]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	add	x3, x3, x3, lsl #31
               	sub	x3, x1, x3
               	ldr	w5, [sp, #0xd0]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x2, #0xfffb             // =65531
               	movk	x2, #0xffff, lsl #16
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	str	w2, [sp, #0xd8]
               	ldr	w1, [x4, x0, lsl #2]
               	cmp	w1, w2
               	cset	x3, hs
               	ldr	w5, [sp, #0xd8]
               	udiv	w5, w1, w5
               	cmp	w3, w5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	w5, [sp, #0xd8]
               	udiv	w17, w1, w5
               	msub	w1, w17, w5, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0xe0]
               	ldr	w1, [x2, x0, lsl #2]
               	ldr	w3, [sp, #0xe0]
               	udiv	w3, w1, w3
               	cmp	w1, w3
               	b.ne	<addr>
               	ldr	w3, [sp, #0xe0]
               	udiv	w17, w1, w3
               	msub	w1, w17, w3, w1
               	cbnz	w1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x10               // =16
               	str	w1, [sp, #0xe8]
               	ldr	w1, [x2, x0, lsl #2]
               	lsr	x3, x1, #4
               	ldr	w4, [sp, #0xe8]
               	udiv	w4, w1, w4
               	cmp	w3, w4
               	b.ne	<addr>
               	and	x3, x1, #0xf
               	ldr	w4, [sp, #0xe8]
               	udiv	w17, w1, w4
               	msub	w1, w17, w4, w1
               	cmp	w3, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x5556             // =21846
               	movk	x3, #0x5555, lsl #16
               	movk	x3, #0x5555, lsl #32
               	movk	x3, #0x5555, lsl #48
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0xf0]
               	ldr	x1, [x4, x0, lsl #3]
               	smulh	x2, x1, x3
               	add	x2, x2, x2, lsr #63
               	ldr	x5, [sp, #0xf0]
               	sdiv	x5, x1, x5
               	cmp	x2, x5
               	b.ne	<addr>
               	add	x2, x2, x2, lsl #1
               	sub	x2, x1, x2
               	ldr	x5, [sp, #0xf0]
               	sdiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	movk	x4, #0x9249, lsl #32
               	movk	x4, #0x4924, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	x1, [sp, #0xf8]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x2, x1, x4
               	asr	x2, x2, #1
               	add	x2, x2, x2, lsr #63
               	ldr	x6, [sp, #0xf8]
               	sdiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0xf8]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	movk	x4, #0x6666, lsl #32
               	movk	x4, #0x6666, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xa                // =10
               	str	x1, [sp, #0x100]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x2, x1, x4
               	asr	x2, x2, #2
               	add	x2, x2, x2, lsr #63
               	ldr	x6, [sp, #0x100]
               	sdiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0x100]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x3e8              // =1000
               	mov	x4, #0xf7cf             // =63439
               	movk	x4, #0xe353, lsl #16
               	movk	x4, #0x9ba5, lsl #32
               	movk	x4, #0x20c4, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x3e8              // =1000
               	str	x1, [sp, #0x108]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x2, x1, x4
               	asr	x2, x2, #7
               	add	x2, x2, x2, lsr #63
               	ldr	x6, [sp, #0x108]
               	sdiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0x108]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x8fe5             // =36837
               	movk	x4, #0x12a2, lsl #16
               	movk	x4, #0x5f31, lsl #32
               	movk	x4, #0x8970, lsl #48
               	mov	x2, #0xca07             // =51719
               	movk	x2, #0x3b9a, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x2, [sp, #0x110]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x3, x1, x4
               	add	x3, x3, x1
               	asr	x3, x3, #29
               	add	x3, x3, x3, lsr #63
               	ldr	x6, [sp, #0x110]
               	sdiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x110]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x3, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x1                // =1
               	movk	x3, #0x4000, lsl #48
               	mov	x4, #0x7fffffffffffffff // =9223372036854775807
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7fffffffffffffff // =9223372036854775807
               	str	x1, [sp, #0x118]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x2, x1, x3
               	asr	x2, x2, #61
               	add	x2, x2, x2, lsr #63
               	ldr	x6, [sp, #0x118]
               	sdiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x4, x1
               	ldr	x6, [sp, #0x118]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x3               // =-3
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	movk	x4, #0x5555, lsl #32
               	movk	x4, #0x5555, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x3               // =-3
               	str	x1, [sp, #0x120]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x2, x1, x4
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	ldr	x6, [sp, #0x120]
               	sdiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0x120]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x7               // =-7
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	movk	x4, #0x9249, lsl #32
               	movk	x4, #0x4924, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #-0x7               // =-7
               	str	x1, [sp, #0x128]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x2, x1, x4
               	asr	x2, x2, #1
               	add	x2, x2, x2, lsr #63
               	neg	x2, x2
               	ldr	x6, [sp, #0x128]
               	sdiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0x128]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x8fe5             // =36837
               	movk	x4, #0x12a2, lsl #16
               	movk	x4, #0x5f31, lsl #32
               	movk	x4, #0x8970, lsl #48
               	mov	x2, #-0xca07            // =-51719
               	movk	x2, #0xc465, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x2, [sp, #0x130]
               	ldr	x1, [x5, x0, lsl #3]
               	smulh	x3, x1, x4
               	add	x3, x3, x1
               	asr	x3, x3, #29
               	add	x3, x3, x3, lsr #63
               	neg	x3, x3
               	ldr	x6, [sp, #0x130]
               	sdiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x130]
               	sdiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x3, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x8000000000000000 // =-9223372036854775808
               	str	x1, [sp, #0x138]
               	ldr	x1, [x4, x0, lsl #3]
               	asr	x2, x1, #63
               	lsr	x2, x2, #1
               	add	x3, x1, x2
               	asr	x5, x3, #63
               	neg	x5, x5
               	ldr	x6, [sp, #0x138]
               	sdiv	x6, x1, x6
               	cmp	x5, x6
               	b.ne	<addr>
               	and	x3, x3, #0x7fffffffffffffff
               	sub	x2, x3, x2
               	ldr	x3, [sp, #0x138]
               	sdiv	x17, x1, x3
               	msub	x1, x17, x3, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x140]
               	ldr	x1, [x2, x0, lsl #3]
               	ldr	x3, [sp, #0x140]
               	sdiv	x3, x1, x3
               	cmp	x1, x3
               	b.ne	<addr>
               	ldr	x3, [sp, #0x140]
               	sdiv	x17, x1, x3
               	msub	x1, x17, x3, x1
               	cbnz	x1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x400              // =1024
               	str	x1, [sp, #0x148]
               	ldr	x1, [x4, x0, lsl #3]
               	asr	x2, x1, #63
               	lsr	x2, x2, #54
               	add	x3, x1, x2
               	asr	x5, x3, #10
               	ldr	x6, [sp, #0x148]
               	sdiv	x6, x1, x6
               	cmp	x5, x6
               	b.ne	<addr>
               	and	x3, x3, #0x3ff
               	sub	x2, x3, x2
               	ldr	x3, [sp, #0x148]
               	sdiv	x17, x1, x3
               	msub	x1, x17, x3, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x400             // =-1024
               	str	x1, [sp, #0x150]
               	ldr	x1, [x4, x0, lsl #3]
               	asr	x2, x1, #63
               	lsr	x2, x2, #54
               	add	x3, x1, x2
               	asr	x5, x3, #10
               	neg	x5, x5
               	ldr	x6, [sp, #0x150]
               	sdiv	x6, x1, x6
               	cmp	x5, x6
               	b.ne	<addr>
               	and	x3, x3, #0x3ff
               	sub	x2, x3, x2
               	ldr	x3, [sp, #0x150]
               	sdiv	x17, x1, x3
               	msub	x1, x17, x3, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xaaab             // =43691
               	movk	x3, #0xaaaa, lsl #16
               	movk	x3, #0xaaaa, lsl #32
               	movk	x3, #0xaaaa, lsl #48
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x3                // =3
               	str	x1, [sp, #0x158]
               	ldr	x1, [x4, x0, lsl #3]
               	umulh	x2, x1, x3
               	lsr	x2, x2, #1
               	ldr	x5, [sp, #0x158]
               	udiv	x5, x1, x5
               	cmp	x2, x5
               	b.ne	<addr>
               	add	x2, x2, x2, lsl #1
               	sub	x2, x1, x2
               	ldr	x5, [sp, #0x158]
               	udiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0x7                // =7
               	mov	x4, #0x2493             // =9363
               	movk	x4, #0x9249, lsl #16
               	movk	x4, #0x4924, lsl #32
               	movk	x4, #0x2492, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0x7                // =7
               	str	x1, [sp, #0x160]
               	ldr	x1, [x5, x0, lsl #3]
               	umulh	x2, x1, x4
               	sub	x6, x1, x2
               	add	x2, x2, x6, lsr #1
               	lsr	x2, x2, #2
               	ldr	x6, [sp, #0x160]
               	udiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0x160]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
               	mov	x4, #0x6667             // =26215
               	movk	x4, #0x6666, lsl #16
               	movk	x4, #0x6666, lsl #32
               	movk	x4, #0x6666, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xa                // =10
               	str	x1, [sp, #0x168]
               	ldr	x1, [x5, x0, lsl #3]
               	lsr	x2, x1, #1
               	umulh	x2, x2, x4
               	lsr	x2, x2, #1
               	ldr	x6, [sp, #0x168]
               	udiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0x168]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xe                // =14
               	mov	x4, #0x4925             // =18725
               	movk	x4, #0x2492, lsl #16
               	movk	x4, #0x9249, lsl #32
               	movk	x4, #0x4924, lsl #48
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	mov	x1, #0xe                // =14
               	str	x1, [sp, #0x170]
               	ldr	x1, [x5, x0, lsl #3]
               	lsr	x2, x1, #1
               	umulh	x2, x2, x4
               	lsr	x2, x2, #1
               	ldr	x6, [sp, #0x170]
               	udiv	x6, x1, x6
               	cmp	x2, x6
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x6, [sp, #0x170]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x4, #0x8fe5             // =36837
               	movk	x4, #0x12a2, lsl #16
               	movk	x4, #0x5f31, lsl #32
               	movk	x4, #0x8970, lsl #48
               	mov	x2, #0xca07             // =51719
               	movk	x2, #0x3b9a, lsl #16
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	str	x2, [sp, #0x178]
               	ldr	x1, [x5, x0, lsl #3]
               	umulh	x3, x1, x4
               	lsr	x3, x3, #29
               	ldr	x6, [sp, #0x178]
               	udiv	x6, x1, x6
               	cmp	x3, x6
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x6, [sp, #0x178]
               	udiv	x17, x1, x6
               	msub	x1, x17, x6, x1
               	cmp	x3, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x2, #-0x7fffffffffffffff // =-9223372036854775807
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x7fffffffffffffff // =-9223372036854775807
               	str	x1, [sp, #0x180]
               	ldr	x1, [x4, x0, lsl #3]
               	cmp	x1, x2
               	cset	x3, hs
               	ldr	x5, [sp, #0x180]
               	udiv	x5, x1, x5
               	cmp	x3, x5
               	b.ne	<addr>
               	msub	x3, x3, x2, x1
               	ldr	x5, [sp, #0x180]
               	udiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	x3, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	mov	x3, #-0x5               // =-5
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #-0x5               // =-5
               	str	x1, [sp, #0x188]
               	ldr	x1, [x4, x0, lsl #3]
               	cmn	x1, #0x5
               	cset	x2, hs
               	ldr	x5, [sp, #0x188]
               	udiv	x5, x1, x5
               	cmp	x2, x5
               	b.ne	<addr>
               	msub	x2, x2, x3, x1
               	ldr	x5, [sp, #0x188]
               	udiv	x17, x1, x5
               	msub	x1, x17, x5, x1
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x190]
               	ldr	x1, [x2, x0, lsl #3]
               	ldr	x3, [sp, #0x190]
               	udiv	x3, x1, x3
               	cmp	x1, x3
               	b.ne	<addr>
               	ldr	x3, [sp, #0x190]
               	udiv	x17, x1, x3
               	msub	x1, x17, x3, x1
               	cbnz	x1, <addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x200]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x200]
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x400              // =1024
               	str	x1, [sp, #0x198]
               	ldr	x1, [x2, x0, lsl #3]
               	lsr	x3, x1, #10
               	ldr	x4, [sp, #0x198]
               	udiv	x4, x1, x4
               	cmp	x3, x4
               	b.ne	<addr>
               	and	x3, x1, #0x3ff
               	ldr	x4, [sp, #0x198]
               	udiv	x17, x1, x4
               	msub	x1, x17, x4, x1
               	cmp	x3, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x14
               	b.lt	<addr>
               	mov	x0, #-0x3039            // =-12345
               	str	w0, [sp, #0x1a0]
               	mov	x0, #-0x4cb             // =-1227
               	movk	x0, #0x8e04, lsl #16
               	movk	x0, #0xfee0, lsl #32
               	str	x0, [sp, #0x1a8]
               	ldrsw	x0, [sp, #0x1a0]
               	neg	x0, x0
               	mov	x17, #0x3039            // =12345
               	cmp	w0, w17
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x1a0]
               	ldr	x0, [sp, #0x1a8]
               	neg	x0, x0
               	mov	x17, #0x4cb             // =1227
               	movk	x17, #0x71fb, lsl #16
               	movk	x17, #0x11f, lsl #32
               	cmp	x0, x17
               	b.ne	<addr>
               	ldr	x0, [sp, #0x1a8]
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5b               // =91
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5a               // =90
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x200]
               	add	sp, sp, #0x1b0
               	ldp	x29, x30, [sp], #0x10
               	ret
