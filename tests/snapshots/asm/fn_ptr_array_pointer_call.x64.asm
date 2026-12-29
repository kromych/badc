
fn_ptr_array_pointer_call.x64:	file format elf64-x86-64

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

<sel>:
               	leaq	<rip>, %rax # <addr>
               	imull	$0xa, %edi, %ecx
               	addl	%esi, %ecx
               	movl	%ecx, <rip> # <addr>
               	retq

<g>:
               	imull	$0xa, %edi, %eax
               	addl	%esi, %eax
               	retq

<main>:
               	pushq	%rax
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, (%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %edi
               	movl	$0x4, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x22, (%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	movl	$0x5, %edi
               	movl	$0x6, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x38, (%rax)
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movl	$0x7, %edi
               	movl	$0x8, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x4e, (%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	movl	$0x2, %esi
               	callq	*<rip> # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x11, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x12, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x13, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x14, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x15, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x16, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x17, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x18, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	callq	*<rip> # <addr>
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0x1c, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
