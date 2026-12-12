
inline_asm_m_operand_array_cast.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x18, %rsp
               	movabsq	$0x1111111111111111, %rax # imm = 0x1111111111111111
               	movq	%rax, (%rsp)
               	movabsq	$0x2222222222222222, %rax # imm = 0x2222222222222222
               	movq	%rax, 0x8(%rsp)
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	leaq	(%rsp), %rdx
               	addq	(%rcx), %rax
               	adcq	0x8(%rcx), %rax
               	adcq	$0x0, %rax
               	movabsq	$0x3333333333333333, %r11 # imm = 0x3333333333333333
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$0x5, (%rsp)
               	movq	$0x9, 0x8(%rsp)
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	leaq	(%rsp), %rdx
               	addq	(%rcx), %rax
               	adcq	0x8(%rcx), %rax
               	adcq	$0x0, %rax
               	cmpq	$0xe, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	(%rsp), %rax
               	leaq	(%rsp), %rcx
               	movq	$0x0, (%rcx)
               	movq	$0x0, 0x8(%rcx)
               	cmpq	$0x0, (%rsp)
               	jne	<addr>
               	cmpq	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
