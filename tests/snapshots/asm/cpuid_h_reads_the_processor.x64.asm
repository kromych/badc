
cpuid_h_reads_the_processor.x64:	file format elf64-x86-64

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
               	subq	$0x60, %rsp
               	pushq	%rbx
               	xorl	%eax, %eax
               	movl	%eax, 0x38(%rsp)
               	movq	%rax, %rcx
               	cpuid
               	movq	%rax, %r8
               	movq	%rbx, %r9
               	leaq	0x38(%rsp), %rsi
               	xorl	%eax, %eax
               	cpuid
               	movq	%rax, %rdi
               	testq	%rsi, %rsi
               	je	<addr>
               	movl	%ebx, 0x38(%rsp)
               	testl	%edi, %edi
               	je	<addr>
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	0x38(%rsp), %eax
               	cmpl	%r9d, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	xorl	%esi, %esi
               	xorl	%eax, %eax
               	cpuid
               	movl	%ebx, 0x58(%rsp)
               	leaq	0x40(%rsp), %rax
               	movl	%ebx, (%rax)
               	movl	%edx, 0x44(%rsp)
               	movl	%ecx, 0x48(%rsp)
               	movb	%sil, 0x4c(%rsp)
               	movsbq	0x40(%rsp,%rsi), %r8
               	cmpl	$0x20, %r8d
               	jl	<addr>
               	movsbq	0x40(%rsp,%rsi), %r8
               	nopl	(%rax)
               	cmpl	$0x7e, %r8d
               	jg	<addr>
               	incq	%rsi
               	cmpl	$0xc, %esi
               	jl	<addr>
               	movq	%rdi, 0x28(%rsp)
               	movq	%rcx, 0x20(%rsp)
               	movq	%rdx, 0x18(%rsp)
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %rbx
               	movq	0x28(%rsp), %rdi
               	movq	0x20(%rsp), %rcx
               	movq	0x18(%rsp), %rdx
               	movq	%rdi, 0x28(%rsp)
               	movq	%rcx, 0x20(%rsp)
               	movq	%rdx, 0x18(%rsp)
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x28(%rsp), %rdi
               	movq	0x20(%rsp), %rcx
               	movq	0x18(%rsp), %rdx
               	testq	%rbx, %rbx
               	jne	<addr>
               	movl	0x58(%rsp), %esi
               	cmpl	$0x756e6547, %esi       # imm = 0x756E6547
               	jne	<addr>
               	cmpl	$0x6c65746e, %ecx       # imm = 0x6C65746E
               	jne	<addr>
               	cmpl	$0x49656e69, %edx       # imm = 0x49656E69
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	testq	%rax, %rax
               	jne	<addr>
               	movl	0x58(%rsp), %eax
               	cmpl	$0x68747541, %eax       # imm = 0x68747541
               	jne	<addr>
               	cmpl	$0x444d4163, %ecx       # imm = 0x444D4163
               	jne	<addr>
               	cmpl	$0x69746e65, %edx       # imm = 0x69746E65
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	$0x80000000, %eax       # imm = 0x80000000
               	xorl	%ecx, %ecx
               	cpuid
               	movq	%rax, %r8
               	movl	$0x80000000, %eax       # imm = 0x80000000
               	cpuid
               	movq	%rax, %rsi
               	cmpl	$0x80000001, %esi       # imm = 0x80000001
               	jb	<addr>
               	cmpl	%r8d, %esi
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	cpuid
               	movq	%rcx, %r8
               	movq	%rdx, %r9
               	xorl	%eax, %eax
               	cpuid
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	cpuid
               	movl	%ebx, 0x58(%rsp)
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	cmpl	%r9d, %edx
               	jne	<addr>
               	testl	$0x4000000, %edx        # imm = 0x4000000
               	jne	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	$0x80000000, %eax       # imm = 0x80000000
               	cpuid
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x80000001, %eax       # imm = 0x80000001
               	jae	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	$0x80000001, %eax       # imm = 0x80000001
               	cpuid
               	movl	%ebx, 0x58(%rsp)
               	testl	$0x20000000, %edx       # imm = 0x20000000
               	je	<addr>
               	leal	0x1(%rdi), %r8d
               	movl	$0x80000000, %eax       # imm = 0x80000000
               	andq	%r8, %rax
               	cpuid
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	%r8d, %eax
               	jae	<addr>
               	incl	%esi
               	movl	$0x80000000, %eax       # imm = 0x80000000
               	andq	%rsi, %rax
               	cpuid
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	%esi, %eax
               	jae	<addr>
               	cmpl	$0x7, %edi
               	jb	<addr>
               	movl	$0x7, %eax
               	xorl	%ecx, %ecx
               	cpuid
               	movq	%rbx, %rsi
               	movq	%rcx, %rdi
               	xorl	%eax, %eax
               	cpuid
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x7, %eax
               	jae	<addr>
               	movl	$0x9, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	$0x7, %eax
               	xorl	%ecx, %ecx
               	cpuid
               	movl	%ebx, 0x58(%rsp)
               	movl	%ebx, %eax
               	cmpl	%esi, %eax
               	jne	<addr>
               	cmpl	%edi, %ecx
               	jne	<addr>
               	leaq	0x50(%rsp), %rax
               	leaq	0x4(%rax), %rdi
               	leaq	0x8(%rax), %r8
               	leaq	0xc(%rax), %r9
               	movl	$0x7, %eax
               	xorl	%ecx, %ecx
               	cpuid
               	movl	%eax, 0x50(%rsp)
               	movl	%ebx, (%rdi)
               	movl	%ecx, (%r8)
               	movl	%edx, (%r9)
               	movl	0x54(%rsp), %eax
               	cmpl	%esi, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	%esi, %eax
               	cpuid
               	movl	%ebx, 0x58(%rsp)
               	movl	$0x8, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
               	movl	%r8d, %eax
               	cpuid
               	movl	%ebx, 0x58(%rsp)
               	jmp	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	addq	$0x60, %rsp
               	retq
