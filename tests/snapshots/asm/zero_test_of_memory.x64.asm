
zero_test_of_memory.x64:	file format elf64-x86-64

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

<set_at16>:
               	cmpw	$0x0, (%rdi,%rsi,2)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<set_at64>:
               	movslq	%esi, %rsi
               	cmpq	$0x0, (%rdi,%rsi,8)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<read_then_clear>:
               	movsbq	%dil, %rdi
               	xorl	%eax, %eax
               	movb	%al, (%rsi)
               	testq	%rdi, %rdi
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	retq

<main>:
               	subq	$0x38, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	xorl	%esi, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	leaq	(%rsp), %rax
               	leaq	0x6(%rax), %rdi
               	movq	$-0x1, %rsi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x8, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x18(%rax), %rdi
               	movq	$-0x1, %rsi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x5, %edi
               	movb	%dil, 0x8(%rsp)
               	leaq	0x8(%rsp), %rsi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movsbq	0x8(%rsp), %rdi
               	testl	%edi, %edi
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x8(%rsp), %rsi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
