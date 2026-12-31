
pragma_pack_bitfield_layout.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	mov	x0, #0x0                // =0
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x28]
               	ldurh	w1, [sp, #0x29]
               	and	x1, x1, #0xffffffffffff8000
               	orr	x1, x1, #0x7ffe
               	sturh	w1, [sp, #0x29]
               	mov	x2, #0x1234             // =4660
               	sturh	w2, [sp, #0x2b]
               	ldr	w2, [sp, #0x28]
               	mov	x17, #0xfe01            // =65025
               	movk	x17, #0x347f, lsl #16
               	eor	x2, x2, x17
               	ldrb	w3, [sp, #0x2c]
               	mov	x17, #0x12              // =18
               	eor	x3, x3, x17
               	orr	x2, x2, x3
               	cbnz	w2, <addr>
               	sbfx	x1, x1, #0, #15
               	cmn	w1, #0x2
               	b.ne	<addr>
               	mov	x1, #0x1                // =1
               	strh	wzr, [sp, #0x28]
               	str	x1, [sp, #0x20]
               	ldur	x1, [sp, #0x21]
               	and	x1, x1, #0xf000000000000000
               	orr	x1, x1, #0xffffffffffffff
               	stur	x1, [sp, #0x21]
               	mov	x2, #0x2                // =2
               	strb	w2, [sp, #0x29]
               	ldr	x3, [sp, #0x20]
               	eor	x3, x3, #0xffffffffffffff01
               	ldrh	w4, [sp, #0x28]
               	eor	x4, x4, #0x200
               	orr	x3, x3, x4
               	cbnz	x3, <addr>
               	sbfx	x1, x1, #0, #60
               	mov	x17, #0xffffffffffffff  // =72057594037927935
               	cmp	x1, x17
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x3, [x1]
               	mov	x17, #0x79a             // =1946
               	movk	x17, #0x23c0, lsl #16
               	movk	x17, #0xdffe, lsl #32
               	movk	x17, #0x27b, lsl #48
               	eor	x3, x3, x17
               	ldur	x4, [x1, #0x7]
               	mov	x17, #0x2               // =2
               	movk	x17, #0x16a2, lsl #16
               	movk	x17, #0x4100, lsl #32
               	movk	x17, #0x1, lsl #48
               	eor	x4, x4, x17
               	orr	x3, x3, x4
               	cbz	x3, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	w3, [x1]
               	and	x3, x3, #0x3fffff
               	cmp	w3, #0x79a
               	b.ne	<addr>
               	ldur	w3, [x1, #0x2]
               	sbfx	x3, x3, #6, #23
               	cmn	w3, #0x771
               	b.ne	<addr>
               	ldur	w3, [x1, #0x5]
               	ubfx	x3, x3, #5, #26
               	mov	x17, #0x13de            // =5086
               	cmp	w3, w17
               	b.ne	<addr>
               	ldrh	w3, [x1, #0x8]
               	sbfx	x3, x3, #7, #5
               	cmp	w3, #0x4
               	b.ne	<addr>
               	ldur	w3, [x1, #0x9]
               	sbfx	x3, x3, #4, #20
               	cmp	w3, #0x16a
               	b.ne	<addr>
               	ldur	w1, [x1, #0xb]
               	ubfx	x1, x1, #8, #20
               	cmp	w1, #0x141
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	xzr, [sp, #0x20]
               	str	wzr, [sp, #0x28]
               	strh	wzr, [sp, #0x2c]
               	strb	w0, [sp, #0x2e]
               	ldr	w1, [sp, #0x20]
               	and	x1, x1, #0xffffffffffc00000
               	mov	x17, #0x79a             // =1946
               	orr	x1, x1, x17
               	str	w1, [sp, #0x20]
               	ldur	w1, [sp, #0x22]
               	and	x1, x1, #0xffffffffe000003f
               	mov	x17, #0x23c0            // =9152
               	movk	x17, #0x1ffe, lsl #16
               	orr	x1, x1, x17
               	stur	w1, [sp, #0x22]
               	ldur	w1, [sp, #0x25]
               	and	x1, x1, #0xffffffff8000001f
               	mov	x17, #0x7bc0            // =31680
               	movk	x17, #0x2, lsl #16
               	orr	x1, x1, x17
               	stur	w1, [sp, #0x25]
               	ldrh	w1, [sp, #0x28]
               	and	x1, x1, #0xfffffffffffff07f
               	orr	x1, x1, #0x200
               	strh	w1, [sp, #0x28]
               	ldur	w1, [sp, #0x29]
               	and	x1, x1, #0xffffffffff00000f
               	mov	x17, #0x16a0            // =5792
               	orr	x1, x1, x17
               	stur	w1, [sp, #0x29]
               	ldur	w1, [sp, #0x2b]
               	and	x1, x1, #0xfffffffff00000ff
               	mov	x17, #0x4100            // =16640
               	movk	x17, #0x1, lsl #16
               	orr	x1, x1, x17
               	stur	w1, [sp, #0x2b]
               	ldr	x1, [sp, #0x20]
               	mov	x17, #0x79a             // =1946
               	movk	x17, #0x23c0, lsl #16
               	movk	x17, #0xdffe, lsl #32
               	movk	x17, #0x27b, lsl #48
               	eor	x1, x1, x17
               	ldur	x3, [sp, #0x27]
               	mov	x17, #0x2               // =2
               	movk	x17, #0x16a2, lsl #16
               	movk	x17, #0x4100, lsl #32
               	movk	x17, #0x1, lsl #48
               	eor	x3, x3, x17
               	orr	x1, x1, x3
               	cbz	x1, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x1                // =1
               	strh	w0, [sp, #0x28]
               	str	x1, [sp, #0x20]
               	ldur	w1, [sp, #0x21]
               	and	x1, x1, #0xffffffffc0000000
               	orr	x1, x1, #0x3fffffff
               	stur	w1, [sp, #0x21]
               	ldur	x1, [sp, #0x22]
               	and	x1, x1, #0xfff00000003fffff
               	mov	x17, #0xaa800000        // =2860515328
               	movk	x17, #0xaaaa, lsl #32
               	movk	x17, #0xa, lsl #48
               	orr	x1, x1, x17
               	stur	x1, [sp, #0x22]
               	ldr	x1, [sp, #0x20]
               	mov	x17, #-0xff             // =-255
               	movk	x17, #0xaabf, lsl #32
               	movk	x17, #0xaaaa, lsl #48
               	eor	x1, x1, x17
               	ldrh	w3, [sp, #0x28]
               	mov	x17, #0xa               // =10
               	eor	x3, x3, x17
               	orr	x1, x1, x3
               	cbnz	x1, <addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x3, [x1]
               	mov	x17, #-0xff             // =-255
               	movk	x17, #0xaabf, lsl #32
               	movk	x17, #0xaaaa, lsl #48
               	eor	x3, x3, x17
               	ldrh	w4, [x1, #0x8]
               	mov	x17, #0xa               // =10
               	eor	x4, x4, x17
               	orr	x3, x3, x4
               	cbnz	x3, <addr>
               	ldur	w3, [sp, #0x21]
               	sbfx	x3, x3, #0, #30
               	cmn	w3, #0x1
               	b.ne	<addr>
               	ldur	x1, [x1, #0x2]
               	sbfx	x1, x1, #22, #30
               	mov	x17, #-0x5556           // =-21846
               	movk	x17, #0xeaaa, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x28]
               	ldurh	w1, [sp, #0x29]
               	and	x1, x1, #0xffffffffffff8000
               	orr	x1, x1, #0x7ffe
               	sturh	w1, [sp, #0x29]
               	mov	x3, #0x3                // =3
               	strb	w3, [sp, #0x2b]
               	ldr	w3, [sp, #0x28]
               	mov	x17, #0xfe01            // =65025
               	movk	x17, #0x37f, lsl #16
               	cmp	w3, w17
               	b.ne	<addr>
               	sbfx	x1, x1, #0, #15
               	cmn	w1, #0x2
               	b.ne	<addr>
               	mov	x1, #0x1                // =1
               	str	w0, [sp, #0x28]
               	str	x1, [sp, #0x20]
               	ldur	x1, [sp, #0x21]
               	and	x1, x1, #0xf000000000000000
               	orr	x1, x1, #0xffffffffffffff
               	stur	x1, [sp, #0x21]
               	strb	w2, [sp, #0x29]
               	ldr	x2, [sp, #0x20]
               	eor	x2, x2, #0xffffffffffffff01
               	ldr	w3, [sp, #0x28]
               	eor	x3, x3, #0x200
               	orr	x2, x2, x3
               	cbnz	x2, <addr>
               	sbfx	x1, x1, #0, #60
               	mov	x17, #0xffffffffffffff  // =72057594037927935
               	cmp	x1, x17
               	b.ne	<addr>
               	mov	x1, #0x1                // =1
               	str	w0, [sp, #0x8]
               	mov	x2, #0x1                // =1
               	str	w0, [sp, #0x18]
               	mov	x3, #0x1                // =1
               	movk	x3, #0xffff, lsl #32
               	movk	x3, #0x3fff, lsl #48
               	str	x2, [sp, #0x10]
               	str	x1, [sp]
               	mov	x1, #0x3fffffff         // =1073741823
               	str	x3, [sp, #0x20]
               	ldur	w2, [sp, #0x11]
               	and	x2, x2, #0xffffffffc0000000
               	orr	x2, x2, x1
               	stur	w2, [sp, #0x11]
               	ldur	w2, [sp, #0x1]
               	and	x2, x2, #0xffffffffc0000000
               	orr	x1, x2, x1
               	stur	w1, [sp, #0x1]
               	mov	x1, #0xaaaa             // =43690
               	movk	x1, #0x2aaa, lsl #16
               	str	w1, [sp, #0x28]
               	ldur	x1, [sp, #0x14]
               	and	x2, x1, #0xfffffff00000003f
               	mov	x1, #0xaa80             // =43648
               	movk	x1, #0xaaaa, lsl #16
               	movk	x1, #0xa, lsl #32
               	orr	x2, x2, x1
               	stur	x2, [sp, #0x14]
               	ldur	x3, [sp, #0x4]
               	and	x3, x3, #0xfffffff00000003f
               	orr	x1, x3, x1
               	stur	x1, [sp, #0x4]
               	ldr	x1, [sp]
               	mov	x17, #-0xff             // =-255
               	movk	x17, #0xaabf, lsl #32
               	movk	x17, #0xaaaa, lsl #48
               	eor	x1, x1, x17
               	ldr	w3, [sp, #0x8]
               	mov	x17, #0xa               // =10
               	eor	x3, x3, x17
               	orr	x1, x1, x3
               	cbnz	x1, <addr>
               	ldr	x1, [sp, #0x10]
               	mov	x17, #-0xff             // =-255
               	movk	x17, #0xaabf, lsl #32
               	movk	x17, #0xaaaa, lsl #48
               	eor	x1, x1, x17
               	ldr	w3, [sp, #0x18]
               	mov	x17, #0xa               // =10
               	eor	x3, x3, x17
               	orr	x1, x1, x3
               	cbnz	x1, <addr>
               	ldr	x1, [sp, #0x20]
               	mov	x17, #0x1               // =1
               	movk	x17, #0xffff, lsl #32
               	movk	x17, #0x3fff, lsl #48
               	eor	x1, x1, x17
               	cbz	x1, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	w1, [sp, #0x1]
               	sbfx	x1, x1, #0, #30
               	cmn	w1, #0x1
               	b.ne	<addr>
               	sbfx	x1, x2, #6, #30
               	mov	x17, #-0x5556           // =-21846
               	movk	x17, #0xeaaa, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w1, [x1]
               	sbfx	x1, x1, #0, #15
               	cmp	w1, #0x6a
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w2, [x1]
               	sbfx	x2, x2, #0, #15
               	cmn	w2, #0x1
               	b.ne	<addr>
               	ldrh	w1, [x1, #0x2]
               	sbfx	x1, x1, #0, #15
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w2, [x1]
               	ldrb	w1, [x1, #0x2]
               	orr	x1, x2, x1, lsl #16
               	sbfx	x1, x1, #0, #22
               	mov	x17, #-0x4240           // =-16960
               	movk	x17, #0xfff0, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w1, [x1]
               	sbfx	x1, x1, #0, #15
               	cmn	w1, #0x3
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w1, [x1]
               	mov	x17, #0x7ffd            // =32765
               	cmp	w1, w17
               	b.ne	<addr>
               	sbfx	x1, x1, #0, #15
               	cmn	w1, #0x3
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
