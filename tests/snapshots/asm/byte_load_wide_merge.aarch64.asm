
byte_load_wide_merge.aarch64:	file format elf64-littleaarch64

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

<load_be32>:
               	ldr	w0, [x0]
               	rev	w0, w0
               	ret

<load_le32>:
               	ldr	w0, [x0]
               	ret

<load_be64>:
               	ldr	x0, [x0]
               	rev	x0, x0
               	ret

<load_le16>:
               	ldrh	w0, [x0]
               	ret

<load_be24>:
               	ldrb	w1, [x0]
               	lsl	x1, x1, #16
               	ldrb	w2, [x0, #0x1]
               	orr	x1, x1, x2, lsl #8
               	ldrb	w0, [x0, #0x2]
               	orr	x0, x1, x0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x2211             // =8721
               	strh	w0, [sp]
               	mov	x0, #0x4433             // =17459
               	strh	w0, [sp, #0x2]
               	mov	x0, #0x6655             // =26197
               	strh	w0, [sp, #0x4]
               	mov	x0, #0x8877             // =34935
               	strh	w0, [sp, #0x6]
               	mov	x0, #0xaa99             // =43673
               	strh	w0, [sp, #0x8]
               	mov	x0, #0xccbb             // =52411
               	strh	w0, [sp, #0xa]
               	mov	x0, #0xeedd             // =61149
               	strh	w0, [sp, #0xc]
               	mov	x0, #0x10ff             // =4351
               	strh	w0, [sp, #0xe]
               	ldr	w0, [sp]
               	rev	w1, w0
               	mov	x17, #0x3344            // =13124
               	movk	x17, #0x1122, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x2211            // =8721
               	movk	x17, #0x4433, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	w0, [sp, #0x1]
               	rev	w0, w0
               	mov	x17, #0x4455            // =17493
               	movk	x17, #0x2233, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	w0, [sp, #0x3]
               	mov	x17, #0x5544            // =21828
               	movk	x17, #0x7766, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp]
               	rev	x0, x0
               	mov	x17, #0x7788            // =30600
               	movk	x17, #0x5566, lsl #16
               	movk	x17, #0x3344, lsl #32
               	movk	x17, #0x1122, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	x0, [sp, #0x1]
               	rev	x0, x0
               	mov	x17, #0x8899            // =34969
               	movk	x17, #0x6677, lsl #16
               	movk	x17, #0x4455, lsl #32
               	movk	x17, #0x2233, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldurh	w0, [sp, #0x5]
               	mov	x17, #0x7766            // =30566
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
