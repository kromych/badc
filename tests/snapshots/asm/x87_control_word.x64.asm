
x87_control_word.x64:	file format elf64-x86-64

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
               	leaq	0x8(%rsp), %rax
               	fnstcw	(%rax)
               	movzwq	0x8(%rsp), %rsi
               	movw	%si, 0x8(%rsp)
               	leaq	0x8(%rsp), %rax
               	fldcw	(%rax)
               	leaq	0x8(%rsp), %rax
               	fnstcw	(%rax)
               	movzwq	0x8(%rsp), %rdx
               	cmpl	%esi, %edx
               	je	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	%esi, %eax
               	andl	$0xfff, %eax            # imm = 0xFFF
               	cmpl	$0x37f, %eax            # imm = 0x37F
               	je	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
