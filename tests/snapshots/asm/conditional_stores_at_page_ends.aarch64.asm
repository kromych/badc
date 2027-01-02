
conditional_stores_at_page_ends.aarch64:	file format elf64-littleaarch64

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

<raise_f64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	x3, x0
               	b.ge	<addr>
               	ldr	d0, [x2, x3, lsl #3]
               	ldr	d1, [x1, x3, lsl #3]
               	fcmpe	d0, d1
               	b.le	<addr>
               	str	d0, [x1, x3, lsl #3]
               	b	<addr>
               	ret

<raise_f32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	x3, x0
               	b.ge	<addr>
               	ldr	s0, [x2, x3, lsl #2]
               	ldr	s1, [x1, x3, lsl #2]
               	fcmpe	s0, s1
               	b.le	<addr>
               	str	s0, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<raise_i64>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	x3, x0
               	b.ge	<addr>
               	ldr	x4, [x2, x3, lsl #3]
               	ldr	x5, [x1, x3, lsl #3]
               	cmp	x4, x5
               	b.le	<addr>
               	str	x4, [x1, x3, lsl #3]
               	b	<addr>
               	ret

<raise_u32>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	x3, x0
               	b.ge	<addr>
               	ldr	w4, [x2, x3, lsl #2]
               	ldr	w5, [x1, x3, lsl #2]
               	cmp	w4, w5
               	b.ls	<addr>
               	str	w4, [x1, x3, lsl #2]
               	b	<addr>
               	ret

<raise_i16>:
               	mov	x3, #0x0                // =0
               	b	<addr>
               	add	x3, x3, #0x1
               	cmp	x3, x0
               	b.ge	<addr>
               	ldrsh	x4, [x2, x3, lsl #1]
               	ldrsh	x5, [x1, x3, lsl #1]
               	cmp	w4, w5
               	b.le	<addr>
               	strh	w4, [x1, x3, lsl #1]
               	b	<addr>
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	str	x26, [sp, #0x30]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x0, #0x1e               // =30
               	bl	<addr>
               	adrp	x1, <page>
               	str	x0, [x1, #0x20]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x24, x0
               	cmn	x24, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x24, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x24, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x25, x0
               	cmn	x25, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x25, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x25, #0x0               // =0
               	cbz	x24, <addr>
               	cbnz	x25, <addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	asr	x1, x0, #63
               	add	x26, x0, x1, lsr #61
               	mov	x20, #0x0               // =0
               	add	x21, x20, x26, asr #3
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x2, x24, x1, lsl #1
               	lsl	x0, x21, #3
               	sub	x22, x2, x0
               	add	x2, x25, x1, lsl #1
               	sub	x23, x2, x0
               	add	x0, x24, x1
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	b	<addr>
               	scvtf	d0, x2
               	str	d0, [x23, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x21
               	b.ge	<addr>
               	mov	x2, #0xd70b             // =55051
               	movk	x2, #0x70a3, lsl #16
               	movk	x2, #0xa3d, lsl #32
               	movk	x2, #0xa3d7, lsl #48
               	umulh	x2, x0, x2
               	lsr	x2, x2, #5
               	mov	x3, #0x32               // =50
               	msub	x2, x2, x3, x0
               	scvtf	d0, x2
               	str	d0, [x22, x0, lsl #3]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x2, #0x5556             // =21846
               	movk	x2, #0x5555, lsl #16
               	movk	x2, #0x5555, lsl #32
               	movk	x2, #0x5555, lsl #48
               	umulh	x2, x0, x2
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cbz	x2, <addr>
               	mov	x2, #0x5a               // =90
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x24, x1
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x2, x23
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	cmp	x0, x21
               	b.ge	<addr>
               	ldr	d0, [x22, x0, lsl #3]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x1, #0x5556             // =21846
               	movk	x1, #0x5555, lsl #16
               	movk	x1, #0x5555, lsl #32
               	movk	x1, #0x5555, lsl #48
               	umulh	x1, x0, x1
               	add	x1, x1, x1, lsl #1
               	sub	x1, x0, x1
               	cbz	x1, <addr>
               	mov	x1, #0x5a               // =90
               	scvtf	d1, x1
               	fcmp	d0, d1
               	b.ne	<addr>
               	b	<addr>
               	mov	x1, #0xd70b             // =55051
               	movk	x1, #0x70a3, lsl #16
               	movk	x1, #0xa3d, lsl #32
               	movk	x1, #0xa3d7, lsl #48
               	umulh	x1, x0, x1
               	lsr	x1, x1, #5
               	mov	x2, #0x32               // =50
               	msub	x1, x1, x2, x0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x21
               	b.lt	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x24, x0
               	cmn	x24, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x24, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x24, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x25, x0
               	cmn	x25, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x25, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x25, #0x0               // =0
               	cbz	x24, <addr>
               	cbnz	x25, <addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	asr	x1, x0, #63
               	add	x26, x0, x1, lsr #62
               	mov	x20, #0x0               // =0
               	add	x21, x20, x26, asr #2
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x2, x24, x1, lsl #1
               	lsl	x0, x21, #2
               	sub	x22, x2, x0
               	add	x2, x25, x1, lsl #1
               	sub	x23, x2, x0
               	add	x0, x24, x1
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	b	<addr>
               	scvtf	s0, x2
               	str	s0, [x23, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	x0, x21
               	b.ge	<addr>
               	mov	x2, #0xd70b             // =55051
               	movk	x2, #0x70a3, lsl #16
               	movk	x2, #0xa3d, lsl #32
               	movk	x2, #0xa3d7, lsl #48
               	umulh	x2, x0, x2
               	lsr	x2, x2, #5
               	mov	x3, #0x32               // =50
               	msub	x2, x2, x3, x0
               	scvtf	s0, x2
               	str	s0, [x22, x0, lsl #2]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x2, #0x5556             // =21846
               	movk	x2, #0x5555, lsl #16
               	movk	x2, #0x5555, lsl #32
               	movk	x2, #0x5555, lsl #48
               	umulh	x2, x0, x2
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cbz	x2, <addr>
               	mov	x2, #0x5a               // =90
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x24, x1
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x21
               	mov	x2, x23
               	mov	x1, x22
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	cmp	x0, x21
               	b.ge	<addr>
               	ldr	s0, [x22, x0, lsl #2]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x1, #0x5556             // =21846
               	movk	x1, #0x5555, lsl #16
               	movk	x1, #0x5555, lsl #32
               	movk	x1, #0x5555, lsl #48
               	umulh	x1, x0, x1
               	add	x1, x1, x1, lsl #1
               	sub	x1, x0, x1
               	cbz	x1, <addr>
               	mov	x1, #0x5a               // =90
               	scvtf	s1, x1
               	fcmp	s0, s1
               	b.ne	<addr>
               	b	<addr>
               	mov	x1, #0xd70b             // =55051
               	movk	x1, #0x70a3, lsl #16
               	movk	x1, #0xa3d, lsl #32
               	movk	x1, #0xa3d7, lsl #48
               	umulh	x1, x0, x1
               	lsr	x1, x1, #5
               	mov	x2, #0x32               // =50
               	msub	x1, x1, x2, x0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x21
               	b.lt	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x21, x0
               	cmn	x21, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x21, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x21, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x23, x0
               	cmn	x23, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x23, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x23, #0x0               // =0
               	cbz	x21, <addr>
               	cbnz	x23, <addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	asr	x1, x0, #63
               	add	x26, x0, x1, lsr #61
               	mov	x20, #0x0               // =0
               	add	x22, x20, x26, asr #3
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x2, x21, x1, lsl #1
               	lsl	x0, x22, #3
               	sub	x24, x2, x0
               	add	x2, x23, x1, lsl #1
               	sub	x25, x2, x0
               	add	x0, x21, x1
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	b	<addr>
               	str	x2, [x25, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.ge	<addr>
               	mov	x2, #0xd70b             // =55051
               	movk	x2, #0x70a3, lsl #16
               	movk	x2, #0xa3d, lsl #32
               	movk	x2, #0xa3d7, lsl #48
               	umulh	x2, x0, x2
               	lsr	x2, x2, #5
               	mov	x3, #0x32               // =50
               	msub	x2, x2, x3, x0
               	str	x2, [x24, x0, lsl #3]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x2, #0x5556             // =21846
               	movk	x2, #0x5555, lsl #16
               	movk	x2, #0x5555, lsl #32
               	movk	x2, #0x5555, lsl #48
               	umulh	x2, x0, x2
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cbz	x2, <addr>
               	mov	x2, #0x5a               // =90
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x21, x1
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x22
               	mov	x2, x25
               	mov	x1, x24
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	cmp	x0, x22
               	b.ge	<addr>
               	ldr	x2, [x24, x0, lsl #3]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x1, #0x5556             // =21846
               	movk	x1, #0x5555, lsl #16
               	movk	x1, #0x5555, lsl #32
               	movk	x1, #0x5555, lsl #48
               	umulh	x1, x0, x1
               	add	x1, x1, x1, lsl #1
               	sub	x1, x0, x1
               	cbz	x1, <addr>
               	mov	x1, #0x5a               // =90
               	cmp	x2, x1
               	b.ne	<addr>
               	b	<addr>
               	mov	x1, #0xd70b             // =55051
               	movk	x1, #0x70a3, lsl #16
               	movk	x1, #0xa3d, lsl #32
               	movk	x1, #0xa3d7, lsl #48
               	umulh	x1, x0, x1
               	lsr	x1, x1, #5
               	mov	x3, #0x32               // =50
               	msub	x1, x1, x3, x0
               	cmp	x2, x1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.lt	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x21, x0
               	cmn	x21, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x21, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x21, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x24, x0
               	cmn	x24, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x24, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x24, #0x0               // =0
               	cbz	x21, <addr>
               	cbnz	x24, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	asr	x1, x0, #63
               	add	x26, x0, x1, lsr #62
               	mov	x20, #0x0               // =0
               	add	x22, x20, x26, asr #2
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x2, x21, x1, lsl #1
               	lsl	x0, x22, #2
               	sub	x23, x2, x0
               	add	x2, x24, x1, lsl #1
               	sub	x25, x2, x0
               	add	x0, x21, x1
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	b	<addr>
               	str	w2, [x25, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.ge	<addr>
               	mov	x2, #0xd70b             // =55051
               	movk	x2, #0x70a3, lsl #16
               	movk	x2, #0xa3d, lsl #32
               	movk	x2, #0xa3d7, lsl #48
               	umulh	x2, x0, x2
               	lsr	x2, x2, #5
               	mov	x3, #0x32               // =50
               	msub	x2, x2, x3, x0
               	str	w2, [x23, x0, lsl #2]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x2, #0x5556             // =21846
               	movk	x2, #0x5555, lsl #16
               	movk	x2, #0x5555, lsl #32
               	movk	x2, #0x5555, lsl #48
               	umulh	x2, x0, x2
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cbz	x2, <addr>
               	mov	x2, #0x5a               // =90
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x21, x1
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x22
               	mov	x2, x25
               	mov	x1, x23
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	cmp	x0, x22
               	b.ge	<addr>
               	ldr	w2, [x23, x0, lsl #2]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x1, #0x5556             // =21846
               	movk	x1, #0x5555, lsl #16
               	movk	x1, #0x5555, lsl #32
               	movk	x1, #0x5555, lsl #48
               	umulh	x1, x0, x1
               	add	x1, x1, x1, lsl #1
               	sub	x1, x0, x1
               	cbz	x1, <addr>
               	mov	x1, #0x5a               // =90
               	cmp	w2, w1
               	b.ne	<addr>
               	b	<addr>
               	mov	x1, #0xd70b             // =55051
               	movk	x1, #0x70a3, lsl #16
               	movk	x1, #0xa3d, lsl #32
               	movk	x1, #0xa3d7, lsl #48
               	umulh	x1, x0, x1
               	lsr	x1, x1, #5
               	mov	x3, #0x32               // =50
               	msub	x1, x1, x3, x0
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.lt	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x21, x0
               	cmn	x21, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x21, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x21, #0x0               // =0
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, x0, lsl #1
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x22               // =34
               	mov	x4, #-0x1               // =-1
               	mov	x5, #0x0                // =0
               	bl	<addr>
               	mov	x24, x0
               	cmn	x24, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x24, x1, lsl #1
               	mov	x2, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x24, #0x0               // =0
               	cbz	x21, <addr>
               	cbnz	x24, <addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x26, x0, x0, lsr #63
               	mov	x20, #0x0               // =0
               	add	x22, x20, x26, asr #1
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x2, x21, x1, lsl #1
               	lsl	x0, x22, #1
               	sub	x23, x2, x0
               	add	x2, x24, x1, lsl #1
               	sub	x25, x2, x0
               	add	x0, x21, x1
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x1, #0x0                // =0
               	mov	x0, x1
               	b	<addr>
               	strh	w2, [x25, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.ge	<addr>
               	mov	x2, #0xd70b             // =55051
               	movk	x2, #0x70a3, lsl #16
               	movk	x2, #0xa3d, lsl #32
               	movk	x2, #0xa3d7, lsl #48
               	umulh	x2, x0, x2
               	lsr	x2, x2, #5
               	mov	x3, #0x32               // =50
               	msub	x2, x2, x3, x0
               	strh	w2, [x23, x0, lsl #1]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x2, #0x5556             // =21846
               	movk	x2, #0x5555, lsl #16
               	movk	x2, #0x5555, lsl #32
               	movk	x2, #0x5555, lsl #48
               	umulh	x2, x0, x2
               	add	x2, x2, x2, lsl #1
               	sub	x2, x0, x2
               	cbz	x2, <addr>
               	mov	x2, #0x5a               // =90
               	b	<addr>
               	mov	x2, x1
               	b	<addr>
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x20]
               	add	x0, x21, x1
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, x22
               	mov	x2, x25
               	mov	x1, x23
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	cmp	x0, x22
               	b.ge	<addr>
               	ldrsh	x2, [x23, x0, lsl #1]
               	cmp	x0, x20
               	b.ge	<addr>
               	mov	x1, #0x5556             // =21846
               	movk	x1, #0x5555, lsl #16
               	movk	x1, #0x5555, lsl #32
               	movk	x1, #0x5555, lsl #48
               	umulh	x1, x0, x1
               	add	x1, x1, x1, lsl #1
               	sub	x1, x0, x1
               	cbz	x1, <addr>
               	mov	x1, #0x5a               // =90
               	cmp	w2, w1
               	b.ne	<addr>
               	b	<addr>
               	mov	x1, #0xd70b             // =55051
               	movk	x1, #0x70a3, lsl #16
               	movk	x1, #0xa3d, lsl #32
               	movk	x1, #0xa3d7, lsl #48
               	umulh	x1, x0, x1
               	lsr	x1, x1, #5
               	mov	x3, #0x32               // =50
               	msub	x1, x1, x3, x0
               	cmp	w2, w1
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	x0, x22
               	b.lt	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x14
               	b.le	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x26, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
