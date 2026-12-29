
chacha20_block_on_a_local_array.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x20, x21, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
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
               	eor	x3, x3, x15
               	ror	w3, w3, #0x10
               	add	x7, x7, x3
               	eor	x11, x11, x7
               	ror	w11, w11, #0x14
               	add	x15, x15, x11
               	eor	x3, x3, x15
               	ror	w3, w3, #0x18
               	add	x7, x7, x3
               	eor	x11, x11, x7
               	ror	w11, w11, #0x19
               	add	x14, x14, x10
               	eor	x2, x2, x14
               	ror	w2, w2, #0x10
               	add	x6, x6, x2
               	eor	x10, x10, x6
               	ror	w10, w10, #0x14
               	add	x14, x14, x10
               	eor	x2, x2, x14
               	ror	w2, w2, #0x18
               	add	x6, x6, x2
               	eor	x10, x10, x6
               	ror	w10, w10, #0x19
               	add	x13, x13, x9
               	eor	x1, x1, x13
               	ror	w1, w1, #0x10
               	add	x5, x5, x1
               	eor	x9, x9, x5
               	ror	w9, w9, #0x14
               	add	x13, x13, x9
               	eor	x1, x1, x13
               	ror	w1, w1, #0x18
               	add	x5, x5, x1
               	eor	x9, x9, x5
               	ror	w9, w9, #0x19
               	add	x12, x12, x8
               	eor	x0, x0, x12
               	ror	w0, w0, #0x10
               	add	x4, x4, x0
               	eor	x8, x8, x4
               	ror	w8, w8, #0x14
               	add	x12, x12, x8
               	eor	x0, x0, x12
               	ror	w0, w0, #0x18
               	add	x4, x4, x0
               	eor	x8, x8, x4
               	ror	w8, w8, #0x19
               	add	x15, x15, x10
               	eor	x0, x0, x15
               	ror	w0, w0, #0x10
               	add	x5, x5, x0
               	eor	x10, x10, x5
               	ror	w10, w10, #0x14
               	add	x15, x15, x10
               	eor	x0, x0, x15
               	ror	w0, w0, #0x18
               	add	x5, x5, x0
               	eor	x10, x10, x5
               	ror	w10, w10, #0x19
               	add	x14, x14, x9
               	eor	x3, x3, x14
               	ror	w3, w3, #0x10
               	add	x4, x4, x3
               	eor	x9, x9, x4
               	ror	w9, w9, #0x14
               	add	x14, x14, x9
               	eor	x3, x3, x14
               	ror	w3, w3, #0x18
               	add	x4, x4, x3
               	eor	x9, x9, x4
               	ror	w9, w9, #0x19
               	add	x13, x13, x8
               	eor	x2, x2, x13
               	ror	w2, w2, #0x10
               	add	x7, x7, x2
               	eor	x8, x8, x7
               	ror	w8, w8, #0x14
               	add	x13, x13, x8
               	eor	x2, x2, x13
               	ror	w2, w2, #0x18
               	add	x7, x7, x2
               	eor	x8, x8, x7
               	ror	w8, w8, #0x19
               	add	x12, x12, x11
               	eor	x1, x1, x12
               	ror	w1, w1, #0x10
               	add	x6, x6, x1
               	eor	x11, x11, x6
               	ror	w11, w11, #0x14
               	add	x12, x12, x11
               	eor	x1, x1, x12
               	ror	w1, w1, #0x18
               	add	x6, x6, x1
               	eor	x11, x11, x6
               	ror	w11, w11, #0x19
               	add	x20, x20, #0x1
               	cmp	w20, #0xa
               	b.lt	<addr>
               	mov	x17, #0x7865            // =30821
               	movk	x17, #0x6170, lsl #16
               	add	x15, x15, x17
               	mov	x17, #0x646e            // =25710
               	movk	x17, #0x3320, lsl #16
               	add	x14, x14, x17
               	mov	x17, #0x2d32            // =11570
               	movk	x17, #0x7962, lsl #16
               	add	x13, x13, x17
               	mov	x17, #0x6574            // =25972
               	movk	x17, #0x6b20, lsl #16
               	add	x12, x12, x17
               	mov	x17, #0x100             // =256
               	movk	x17, #0x302, lsl #16
               	add	x11, x11, x17
               	mov	x17, #0x504             // =1284
               	movk	x17, #0x706, lsl #16
               	add	x10, x10, x17
               	mov	x17, #0x908             // =2312
               	movk	x17, #0xb0a, lsl #16
               	add	x9, x9, x17
               	mov	x17, #0xd0c             // =3340
               	movk	x17, #0xf0e, lsl #16
               	add	x8, x8, x17
               	mov	x17, #0x1110            // =4368
               	movk	x17, #0x1312, lsl #16
               	add	x7, x7, x17
               	mov	x17, #0x1514            // =5396
               	movk	x17, #0x1716, lsl #16
               	add	x6, x6, x17
               	mov	x17, #0x1918            // =6424
               	movk	x17, #0x1b1a, lsl #16
               	add	x5, x5, x17
               	mov	x17, #0x1d1c            // =7452
               	movk	x17, #0x1f1e, lsl #16
               	add	x4, x4, x17
               	add	x3, x3, #0x1
               	mov	x17, #0x9000000         // =150994944
               	add	x20, x2, x17
               	mov	x17, #0x4a000000        // =1241513984
               	add	x21, x1, x17
               	mov	x1, #0x0                // =0
               	mov	x17, #0xf110            // =61712
               	movk	x17, #0xe4e7, lsl #16
               	cmp	w15, w17
               	b.eq	<addr>
               	add	x0, x1, #0x1
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	mov	x1, #0x1                // =1
               	mov	x17, #0x3bd1            // =15313
               	movk	x17, #0x1559, lsl #16
               	cmp	w14, w17
               	b.ne	<addr>
               	mov	x1, #0x2                // =2
               	mov	x17, #0xf50             // =3920
               	movk	x17, #0x1fdd, lsl #16
               	cmp	w13, w17
               	b.ne	<addr>
               	mov	x1, #0x3                // =3
               	mov	x17, #0x20a3            // =8355
               	movk	x17, #0xc471, lsl #16
               	cmp	w12, w17
               	b.ne	<addr>
               	mov	x1, #0x4                // =4
               	mov	x17, #0xd1c7            // =53703
               	movk	x17, #0xc7f4, lsl #16
               	cmp	w11, w17
               	b.ne	<addr>
               	mov	x1, #0x5                // =5
               	mov	x17, #0xc033            // =49203
               	movk	x17, #0x368, lsl #16
               	cmp	w10, w17
               	b.ne	<addr>
               	mov	x1, #0x6                // =6
               	mov	x17, #0x2204            // =8708
               	movk	x17, #0x9aaa, lsl #16
               	cmp	w9, w17
               	b.ne	<addr>
               	mov	x1, #0x7                // =7
               	mov	x17, #0xd4c3            // =54467
               	movk	x17, #0x4e6c, lsl #16
               	cmp	w8, w17
               	b.ne	<addr>
               	mov	x1, #0x8                // =8
               	mov	x17, #0x82d2            // =33490
               	movk	x17, #0x4664, lsl #16
               	cmp	w7, w17
               	b.ne	<addr>
               	mov	x1, #0x9                // =9
               	mov	x17, #0x9f07            // =40711
               	movk	x17, #0x9aa, lsl #16
               	cmp	w6, w17
               	b.ne	<addr>
               	mov	x1, #0xa                // =10
               	mov	x17, #0xc214            // =49684
               	movk	x17, #0x5d7, lsl #16
               	cmp	w5, w17
               	b.ne	<addr>
               	mov	x1, #0xb                // =11
               	mov	x17, #0x8bd9            // =35801
               	movk	x17, #0xa202, lsl #16
               	cmp	w4, w17
               	b.ne	<addr>
               	mov	x1, #0xc                // =12
               	mov	x17, #0x12b5            // =4789
               	movk	x17, #0xd19c, lsl #16
               	cmp	w3, w17
               	b.ne	<addr>
               	mov	x1, #0xd                // =13
               	mov	x17, #0x16de            // =5854
               	movk	x17, #0xb94e, lsl #16
               	cmp	w20, w17
               	b.ne	<addr>
               	mov	x1, #0xe                // =14
               	mov	x17, #0xd0cb            // =53451
               	movk	x17, #0xe883, lsl #16
               	cmp	w21, w17
               	b.ne	<addr>
               	mov	x1, #0xf                // =15
               	mov	x17, #0x50a2            // =20642
               	movk	x17, #0x4e3c, lsl #16
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
