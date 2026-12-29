
offsetof_multi_runtime_subscript.x64:	file format elf64-x86-64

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
               	xorl	%edx, %edx
               	imull	$0x7, %edx, %eax
               	movl	%eax, %ecx
               	shll	%ecx
               	leal	0x2(%rcx), %esi
               	imull	$0xe, %edx, %ecx
               	leal	0x2(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x1(%rax), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	leal	0x4(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	%cs:0x2(%rax), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	leal	0x6(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x3(%rax), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	leal	0x8(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x4(%rax), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	leal	0xa(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	%cs:0x5(%rax), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	leal	0xc(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	addl	$0x6, %eax
               	shll	%eax
               	addl	$0x2, %eax
               	addl	$0xe, %ecx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	incl	%edx
               	cmpl	$0x5, %edx
               	jl	<addr>
               	xorl	%eax, %eax
               	leal	(%rax,%rax,2), %edx
               	movl	%edx, %esi
               	shll	%esi
               	movl	%esi, %ecx
               	shll	$0x2, %ecx
               	leal	0x48(%rcx), %edi
               	imull	$0x18, %eax, %ecx
               	leal	0x48(%rcx), %r8d
               	cmpl	%edi, %r8d
               	jne	<addr>
               	incl	%esi
               	shll	$0x2, %esi
               	addl	$0x48, %esi
               	leal	0x4c(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x1(%rdx), %esi
               	shll	%esi
               	movl	%esi, %edi
               	shll	$0x2, %edi
               	addl	$0x48, %edi
               	leal	0x50(%rcx), %r8d
               	cmpl	%edi, %r8d
               	jne	<addr>
               	incl	%esi
               	shll	$0x2, %esi
               	addl	$0x48, %esi
               	leal	0x54(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	addl	$0x2, %edx
               	shll	%edx
               	movl	%edx, %esi
               	shll	$0x2, %esi
               	addl	$0x48, %esi
               	leal	0x58(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	incl	%edx
               	shll	$0x2, %edx
               	addl	$0x48, %edx
               	addl	$0x5c, %ecx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incl	%eax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%edx, %edx
               	imull	$0x34, %edx, %ecx
               	leal	0xac(%rcx), %eax
               	leal	0x4(%rax), %esi
               	leal	0xb0(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x8(%rax), %esi
               	leal	0xb4(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0xc(%rax), %edi
               	leal	0xc(%rcx), %esi
               	leal	0xac(%rsi), %r8d
               	cmpl	%edi, %r8d
               	jne	<addr>
               	leal	%cs:0x10(%rax), %edi
               	leal	%cs:0xb0(%rsi), %r8d
               	cmpl	%edi, %r8d
               	jne	<addr>
               	leal	0x14(%rax), %edi
               	addl	$0xb4, %esi
               	cmpl	%edi, %esi
               	jne	<addr>
               	leal	0x18(%rax), %edi
               	leal	0x18(%rcx), %esi
               	leal	0xac(%rsi), %r8d
               	cmpl	%edi, %r8d
               	jne	<addr>
               	leal	0x1c(%rax), %edi
               	leal	0xb0(%rsi), %r8d
               	cmpl	%edi, %r8d
               	jne	<addr>
               	leal	0x20(%rax), %edi
               	addl	$0xb4, %esi
               	cmpl	%edi, %esi
               	jne	<addr>
               	leal	0x24(%rax), %esi
               	addl	$0x24, %ecx
               	leal	0xac(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x28(%rax), %esi
               	leal	0xb0(%rcx), %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	addl	$0x2c, %eax
               	addl	$0xb4, %ecx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	incl	%edx
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %edx
               	jl	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x6, %eax
               	retq
               	movl	$0x2, %eax
               	retq
               	movl	$0x1, %eax
               	retq
