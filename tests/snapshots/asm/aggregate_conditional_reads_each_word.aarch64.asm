
aggregate_conditional_reads_each_word.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x24]
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x20]
               	cmp	w3, #0x0
               	mov	x16, #0x5               // =5
               	csel	x3, x16, xzr, ge
               	eor	x1, x1, x3
               	str	w1, [x0, #0x24]
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	ldrsw	x0, [x2, #0x20]
               	cmp	w0, #0x0
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x2                // =2
               	ret
