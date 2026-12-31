
function_end_reached_in_an_aggregate_function.x64:	file format elf64-x86-64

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

<memory>:
               	movq	%rdi, %rax
               	testl	%esi, %esi
               	je	<addr>
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	retq
               	xorl	%eax, %eax
               	retq

<integer>:
               	testl	%edi, %edi
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	retq

<floating>:
               	testl	%edi, %edi
               	je	<addr>
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	retq
               	retq

<main>:
               	subq	$0x28, %rsp
               	movl	<rip>, %esi # <addr>
               	leaq	0x8(%rsp), %rdi
               	callq	<addr>
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	testl	%eax, %eax
               	sete	%sil
               	movzbq	%sil, %rsi
               	leaq	0x8(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x3, 0x18(%rsp)
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	testl	%eax, %eax
               	sete	%dil
               	movzbq	%dil, %rdi
               	callq	<addr>
               	cmpq	$0x4, %rax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	testl	%eax, %eax
               	sete	%dil
               	movzbq	%dil, %rdi
               	callq	<addr>
               	ucomisd	<rip>, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
