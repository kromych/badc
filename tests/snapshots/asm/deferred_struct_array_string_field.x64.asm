
deferred_struct_array_string_field.x64:	file format elf64-x86-64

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

<check>:
               	movq	(%rdi), %rax
               	movsbq	(%rax), %rax
               	movsbq	(%rsi), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	0x10(%rdi), %rax
               	movsbq	(%rax), %rax
               	movsbq	(%rdx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rsi,%rax)
               	jne	<addr>
               	movq	(%rdi), %rcx
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	movq	(%rdi), %rcx
               	movsbq	(%rcx,%rax), %rcx
               	movsbq	(%rsi,%rax), %r8
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rsi,%rax)
               	jne	<addr>
               	jmp	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	movq	0x10(%rdi), %rcx
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	movq	%cs:0x10(%rdi), %rcx
               	movsbq	(%rcx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<main>:
               	leaq	<rip>, %rcx
               	leaq	<rip>, %r8
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x61, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x62, (%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	nopl	(%rax,%rax)
               	cmpb	$0x0, (%rdx,%rax)
               	je	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	movsbq	(%rcx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	cmpb	$0x0, (%r8,%rax)
               	jne	<addr>
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	movsbq	%cs:(%rcx,%rax), %rdx
               	movsbq	(%r8,%rax), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%r8,%rax)
               	jne	<addr>
               	jmp	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rcx
               	leaq	<rip>, %rdx
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x63, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x64, (%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	cmpb	$0x0, (%rsi,%rax)
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	movsbq	(%rcx,%rax), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	movsbq	(%rcx,%rax), %rsi
               	movsbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rcx
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rsi
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	cmpb	$0x0, (%rsi,%rax)
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	movsbq	(%rcx,%rax), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	movl	$0x4, %eax
               	retq
               	leaq	<rip>, %rcx
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	nopl	(%rax)
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	movsbq	(%rcx,%rax), %rsi
               	movsbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	leaq	<rip>, %rcx
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rsi
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	nopl	(%rax)
               	cmpb	$0x0, (%rsi,%rax)
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	movsbq	(%rcx,%rax), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	nop
               	jmp	<addr>
               	movl	$0x5, %eax
               	retq
               	leaq	<rip>, %rcx
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	movsbq	(%rcx,%rax), %rsi
               	movsbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	leaq	<rip>, %rcx
               	leaq	<rip>, %rdx
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x6a, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x6b, (%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	cmpb	$0x0, (%rsi,%rax)
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	movsbq	(%rcx,%rax), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	nopw	(%rax,%rax)
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	movsbq	(%rcx,%rax), %rsi
               	movsbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rdx,%rax)
               	jne	<addr>
               	jmp	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
