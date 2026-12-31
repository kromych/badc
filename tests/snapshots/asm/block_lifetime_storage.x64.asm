
block_lifetime_storage.x64:	file format elf64-x86-64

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

<volatiles>:
               	subq	$0x18, %rsp
               	movl	$0x1, (%rsp)
               	movl	(%rsp), %eax
               	incl	%eax
               	movl	%eax, (%rsp)
               	movl	(%rsp), %eax
               	movl	$0x3, 0x8(%rsp)
               	movl	0x8(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x8(%rsp)
               	movl	0x8(%rsp), %ecx
               	addl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x18, %rsp
               	movl	$0x1, 0x8(%rsp)
               	leaq	0x8(%rsp), %rax
               	addl	$0xa, (%rax)
               	movl	0x8(%rsp), %edx
               	movl	$0x2, %ecx
               	movl	%ecx, 0x8(%rsp)
               	addl	$0x14, (%rax)
               	addl	0x8(%rsp), %edx
               	movl	$0x3, %esi
               	movl	%esi, 0x8(%rsp)
               	movq	%rax, <rip> # <addr>
               	addl	$0x1e, (%rax)
               	addl	0x8(%rsp), %edx
               	movl	$0x4, %edi
               	movl	%edi, 0x8(%rsp)
               	movq	%rax, <rip> # <addr>
               	addl	$0x28, (%rax)
               	addl	0x8(%rsp), %edx
               	cmpl	$0x6e, %edx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x5, (%rsp)
               	leaq	(%rsp), %rdx
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, 0x8(%rsp)
               	movq	%rax, <rip> # <addr>
               	addl	$0x1, (%rax)
               	cmpl	$0x7, 0x8(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	movq	%rdx, <rip> # <addr>
               	addl	$0x64, (%rdx)
               	cmpl	$0x69, (%rsp)
               	jne	<addr>
               	movl	$0x7, 0x8(%rsp)
               	movq	%rax, <rip> # <addr>
               	movl	(%rax), %edx
               	shll	%edx
               	movl	%edx, (%rax)
               	movslq	0x8(%rsp), %r8
               	movabsq	$0x1122334455667788, %rdx # imm = 0x1122334455667788
               	movq	%rdx, 0x8(%rsp)
               	movq	%rax, <rip> # <addr>
               	xorq	$0x1, (%rax)
               	movq	<rip>, %rdx # <addr>
               	movq	(%rdx), %rdx
               	addq	%r8, %rdx
               	movl	$0x9, 0x8(%rsp)
               	movq	%rax, <rip> # <addr>
               	addl	$0x1, (%rax)
               	movslq	0x8(%rsp), %r8
               	addq	%r8, %rdx
               	movabsq	$0x11223344556677a1, %r11 # imm = 0x11223344556677A1
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rsi, %rax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x0, 0x8(%rsp)
               	addl	$0x1, (%rax)
               	movl	0x8(%rsp), %edx
               	movl	$0x0, 0x8(%rsp)
               	addl	$0x2, (%rax)
               	addl	0x8(%rsp), %edx
               	movl	$0x1, 0x8(%rsp)
               	addl	$0x1, (%rax)
               	addl	0x8(%rsp), %edx
               	movl	$0x1, 0x8(%rsp)
               	addl	$0x2, (%rax)
               	addl	0x8(%rsp), %edx
               	movl	%ecx, 0x8(%rsp)
               	addl	$0x1, (%rax)
               	addl	0x8(%rsp), %edx
               	movl	%ecx, 0x8(%rsp)
               	movq	%rax, <rip> # <addr>
               	addl	$0x2, (%rax)
               	movl	%edx, %eax
               	addl	0x8(%rsp), %eax
               	cmpl	$0xf, %eax
               	je	<addr>
               	movq	%rdi, %rax
               	addq	$0x18, %rsp
               	retq
               	callq	<addr>
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
