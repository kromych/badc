
chacha20_block_on_a_local_array.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x60]!
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x15, #0x7865            // =30821
               	movk	x15, #0x6170, lsl #16
               	mov	x14, #0x646e            // =25710
               	movk	x14, #0x3320, lsl #16
               	mov	x13, #0x2d32            // =11570
               	movk	x13, #0x7962, lsl #16
               	mov	x12, #0x6574            // =25972
               	movk	x12, #0x6b20, lsl #16
               	mov	x11, #0x100             // =256
               	movk	x11, #0x302, lsl #16
               	mov	x10, #0x504             // =1284
               	movk	x10, #0x706, lsl #16
               	mov	x9, #0x908              // =2312
               	movk	x9, #0xb0a, lsl #16
               	mov	x8, #0xd0c              // =3340
               	movk	x8, #0xf0e, lsl #16
               	mov	x7, #0x1110             // =4368
               	movk	x7, #0x1312, lsl #16
               	mov	x6, #0x1514             // =5396
               	movk	x6, #0x1716, lsl #16
               	mov	x5, #0x1918             // =6424
               	movk	x5, #0x1b1a, lsl #16
               	mov	x4, #0x1d1c             // =7452
               	movk	x4, #0x1f1e, lsl #16
               	mov	x3, #0x1                // =1
               	mov	x2, #0x9000000          // =150994944
               	mov	x1, #0x4a000000         // =1241513984
               	mov	x0, #0x0                // =0
               	mov	x20, x0
               	add	x15, x15, x11
               	mov	w3, w3
               	mov	w21, w15
               	eor	x3, x3, x21
               	ror	w3, w3, #0x10
               	add	x7, x7, x3
               	mov	w11, w11
               	mov	w21, w7
               	eor	x11, x11, x21
               	ror	w11, w11, #0x14
               	add	x15, x15, x11
               	mov	w3, w3
               	mov	w21, w15
               	eor	x3, x3, x21
               	ror	w3, w3, #0x18
               	add	x7, x7, x3
               	mov	w11, w11
               	mov	w21, w7
               	eor	x11, x11, x21
               	ror	w11, w11, #0x19
               	add	x14, x14, x10
               	mov	w2, w2
               	mov	w21, w14
               	eor	x2, x2, x21
               	ror	w2, w2, #0x10
               	add	x6, x6, x2
               	mov	w10, w10
               	mov	w21, w6
               	eor	x10, x10, x21
               	ror	w10, w10, #0x14
               	add	x14, x14, x10
               	mov	w2, w2
               	mov	w21, w14
               	eor	x2, x2, x21
               	ror	w2, w2, #0x18
               	add	x6, x6, x2
               	mov	w10, w10
               	mov	w21, w6
               	eor	x10, x10, x21
               	ror	w10, w10, #0x19
               	add	x13, x13, x9
               	mov	w1, w1
               	mov	w21, w13
               	eor	x1, x1, x21
               	ror	w1, w1, #0x10
               	add	x5, x5, x1
               	mov	w9, w9
               	mov	w21, w5
               	eor	x9, x9, x21
               	ror	w9, w9, #0x14
               	add	x13, x13, x9
               	mov	w1, w1
               	mov	w21, w13
               	eor	x1, x1, x21
               	ror	w1, w1, #0x18
               	add	x5, x5, x1
               	mov	w9, w9
               	mov	w21, w5
               	eor	x9, x9, x21
               	ror	w9, w9, #0x19
               	add	x12, x12, x8
               	mov	w0, w0
               	mov	w21, w12
               	eor	x0, x0, x21
               	ror	w0, w0, #0x10
               	add	x4, x4, x0
               	mov	w8, w8
               	mov	w21, w4
               	eor	x8, x8, x21
               	ror	w8, w8, #0x14
               	add	x12, x12, x8
               	mov	w0, w0
               	mov	w21, w12
               	eor	x0, x0, x21
               	ror	w0, w0, #0x18
               	add	x4, x4, x0
               	mov	w8, w8
               	mov	w21, w4
               	eor	x8, x8, x21
               	ror	w8, w8, #0x19
               	add	x15, x15, x10
               	mov	w0, w0
               	mov	w21, w15
               	eor	x0, x0, x21
               	ror	w0, w0, #0x10
               	add	x5, x5, x0
               	mov	w10, w10
               	mov	w21, w5
               	eor	x10, x10, x21
               	ror	w10, w10, #0x14
               	add	x15, x15, x10
               	mov	w0, w0
               	mov	w21, w15
               	eor	x0, x0, x21
               	ror	w0, w0, #0x18
               	add	x5, x5, x0
               	mov	w10, w10
               	mov	w21, w5
               	eor	x10, x10, x21
               	ror	w10, w10, #0x19
               	add	x14, x14, x9
               	mov	w3, w3
               	mov	w21, w14
               	eor	x3, x3, x21
               	ror	w3, w3, #0x10
               	add	x4, x4, x3
               	mov	w9, w9
               	mov	w21, w4
               	eor	x9, x9, x21
               	ror	w9, w9, #0x14
               	add	x14, x14, x9
               	mov	w3, w3
               	mov	w21, w14
               	eor	x3, x3, x21
               	ror	w3, w3, #0x18
               	add	x4, x4, x3
               	mov	w9, w9
               	mov	w21, w4
               	eor	x9, x9, x21
               	ror	w9, w9, #0x19
               	add	x13, x13, x8
               	mov	w2, w2
               	mov	w21, w13
               	eor	x2, x2, x21
               	ror	w2, w2, #0x10
               	add	x7, x7, x2
               	mov	w8, w8
               	mov	w21, w7
               	eor	x8, x8, x21
               	ror	w8, w8, #0x14
               	add	x13, x13, x8
               	mov	w2, w2
               	mov	w21, w13
               	eor	x2, x2, x21
               	ror	w2, w2, #0x18
               	add	x7, x7, x2
               	mov	w8, w8
               	mov	w21, w7
               	eor	x8, x8, x21
               	ror	w8, w8, #0x19
               	add	x12, x12, x11
               	mov	w1, w1
               	mov	w21, w12
               	eor	x1, x1, x21
               	ror	w1, w1, #0x10
               	add	x6, x6, x1
               	mov	w11, w11
               	mov	w21, w6
               	eor	x11, x11, x21
               	ror	w11, w11, #0x14
               	add	x12, x12, x11
               	mov	w1, w1
               	mov	w21, w12
               	eor	x1, x1, x21
               	ror	w1, w1, #0x18
               	add	x6, x6, x1
               	mov	w11, w11
               	mov	w21, w6
               	eor	x11, x11, x21
               	ror	w11, w11, #0x19
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.lt	<addr>
               	mov	x17, #0x7865            // =30821
               	movk	x17, #0x6170, lsl #16
               	add	x15, x15, x17
               	stur	w15, [x29, #-0x40]
               	mov	x17, #0x646e            // =25710
               	movk	x17, #0x3320, lsl #16
               	add	x14, x14, x17
               	stur	w14, [x29, #-0x3c]
               	mov	x17, #0x2d32            // =11570
               	movk	x17, #0x7962, lsl #16
               	add	x13, x13, x17
               	stur	w13, [x29, #-0x38]
               	mov	x17, #0x6574            // =25972
               	movk	x17, #0x6b20, lsl #16
               	add	x12, x12, x17
               	stur	w12, [x29, #-0x34]
               	mov	x17, #0x100             // =256
               	movk	x17, #0x302, lsl #16
               	add	x11, x11, x17
               	stur	w11, [x29, #-0x30]
               	mov	x17, #0x504             // =1284
               	movk	x17, #0x706, lsl #16
               	add	x10, x10, x17
               	stur	w10, [x29, #-0x2c]
               	mov	x17, #0x908             // =2312
               	movk	x17, #0xb0a, lsl #16
               	add	x9, x9, x17
               	stur	w9, [x29, #-0x28]
               	mov	x17, #0xd0c             // =3340
               	movk	x17, #0xf0e, lsl #16
               	add	x8, x8, x17
               	stur	w8, [x29, #-0x24]
               	mov	x17, #0x1110            // =4368
               	movk	x17, #0x1312, lsl #16
               	add	x7, x7, x17
               	stur	w7, [x29, #-0x20]
               	mov	x17, #0x1514            // =5396
               	movk	x17, #0x1716, lsl #16
               	add	x6, x6, x17
               	stur	w6, [x29, #-0x1c]
               	mov	x17, #0x1918            // =6424
               	movk	x17, #0x1b1a, lsl #16
               	add	x5, x5, x17
               	stur	w5, [x29, #-0x18]
               	mov	x17, #0x1d1c            // =7452
               	movk	x17, #0x1f1e, lsl #16
               	add	x4, x4, x17
               	stur	w4, [x29, #-0x14]
               	add	x3, x3, #0x1
               	stur	w3, [x29, #-0x10]
               	mov	x17, #0x9000000         // =150994944
               	add	x2, x2, x17
               	stur	w2, [x29, #-0xc]
               	mov	x17, #0x4a000000        // =1241513984
               	add	x1, x1, x17
               	stur	w1, [x29, #-0x8]
               	stur	w0, [x29, #-0x4]
               	mov	x0, #0x0                // =0
               	ldur	w1, [x29, #-0x40]
               	mov	x17, #0xf110            // =61712
               	movk	x17, #0xe4e7, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	add	x0, x0, #0x1
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x1                // =1
               	ldur	w1, [x29, #-0x3c]
               	mov	x17, #0x3bd1            // =15313
               	movk	x17, #0x1559, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	ldur	w1, [x29, #-0x38]
               	mov	x17, #0xf50             // =3920
               	movk	x17, #0x1fdd, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x3                // =3
               	ldur	w1, [x29, #-0x34]
               	mov	x17, #0x20a3            // =8355
               	movk	x17, #0xc471, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x4                // =4
               	ldur	w1, [x29, #-0x30]
               	mov	x17, #0xd1c7            // =53703
               	movk	x17, #0xc7f4, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x5                // =5
               	ldur	w1, [x29, #-0x2c]
               	mov	x17, #0xc033            // =49203
               	movk	x17, #0x368, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x6                // =6
               	ldur	w1, [x29, #-0x28]
               	mov	x17, #0x2204            // =8708
               	movk	x17, #0x9aaa, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x7                // =7
               	ldur	w1, [x29, #-0x24]
               	mov	x17, #0xd4c3            // =54467
               	movk	x17, #0x4e6c, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x8                // =8
               	ldur	w1, [x29, #-0x20]
               	mov	x17, #0x82d2            // =33490
               	movk	x17, #0x4664, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x9                // =9
               	ldur	w1, [x29, #-0x1c]
               	mov	x17, #0x9f07            // =40711
               	movk	x17, #0x9aa, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0xa                // =10
               	ldur	w1, [x29, #-0x18]
               	mov	x17, #0xc214            // =49684
               	movk	x17, #0x5d7, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	ldur	w1, [x29, #-0x14]
               	mov	x17, #0x8bd9            // =35801
               	movk	x17, #0xa202, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0xc                // =12
               	ldur	w1, [x29, #-0x10]
               	mov	x17, #0x12b5            // =4789
               	movk	x17, #0xd19c, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0xd                // =13
               	ldur	w1, [x29, #-0xc]
               	mov	x17, #0x16de            // =5854
               	movk	x17, #0xb94e, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0xe                // =14
               	ldur	w1, [x29, #-0x8]
               	mov	x17, #0xd0cb            // =53451
               	movk	x17, #0xe883, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0xf                // =15
               	ldur	w1, [x29, #-0x4]
               	mov	x17, #0x50a2            // =20642
               	movk	x17, #0x4e3c, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x50]
               	ldp	x20, x21, [sp], #0x60
               	ret
