
over_aligned_stack_arguments.x64:	file format elf64-x86-64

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

<ninth>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	vmovups	%ymm1, (%rsp)
               	vmovups	%ymm2, (%rsp)
               	vmovups	%ymm3, (%rsp)
               	vmovups	%ymm4, (%rsp)
               	vmovups	%ymm5, (%rsp)
               	vmovups	%ymm6, (%rsp)
               	leaq	0x20(%rsp), %rax
               	vxorps	%xmm1, %xmm1, %xmm1
               	movss	0x20(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	movss	0x24(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x28(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x2c(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x30(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x34(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x38(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x3c(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	vaddss	%xmm0, %xmm1, %xmm0
               	vextracti128	$0x1, %ymm7, %xmm1
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	addss	%xmm1, %xmm0
               	movsd	0x30(%rbp), %xmm1
               	cvtsd2ss	%xmm1, %xmm1
               	addss	%xmm1, %xmm0
               	andq	$0x1f, %rax
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	addss	%xmm1, %xmm0
               	vzeroupper
               	leave
               	retq

<first>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x20, %rsp
               	andq	$-0x20, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	leaq	(%rsp), %rax
               	imulq	$0xa, (%rsp), %rcx
               	addq	0x8(%rsp), %rcx
               	imulq	$0xa, %rcx, %rcx
               	addq	0x10(%rsp), %rcx
               	imulq	$0xa, %rcx, %rcx
               	addq	0x18(%rsp), %rcx
               	imulq	$0xa, %rcx, %rcx
               	addq	%rdi, %rcx
               	andq	$0x1f, %rax
               	imulq	$0x186a0, %rax, %rax    # imm = 0x186A0
               	addq	%rcx, %rax
               	leave
               	retq

<between>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xc0, %rsp
               	andq	$-0x40, %rsp
               	movq	0x30(%rbp), %r10
               	movq	%r10, 0x40(%rsp)
               	movq	0x38(%rbp), %r10
               	movq	%r10, 0x48(%rsp)
               	movq	0x40(%rbp), %r10
               	movq	%r10, 0x50(%rsp)
               	movq	0x48(%rbp), %r10
               	movq	%r10, 0x58(%rsp)
               	movq	0x90(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x98(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0xa0(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0xa8(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0xb0(%rbp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0xb8(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0xc0(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0xc8(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	0xd0(%rbp), %r10
               	movq	%r10, 0x60(%rsp)
               	movq	0xd8(%rbp), %r10
               	movq	%r10, 0x68(%rsp)
               	movq	0xe0(%rbp), %r10
               	movq	%r10, 0x70(%rsp)
               	movq	0xe8(%rbp), %r10
               	movq	%r10, 0x78(%rsp)
               	movq	0xf0(%rbp), %r10
               	movq	%r10, 0x80(%rsp)
               	movq	0xf8(%rbp), %r10
               	movq	%r10, 0x88(%rsp)
               	movq	0x100(%rbp), %r10
               	movq	%r10, 0x90(%rsp)
               	movq	0x108(%rbp), %r10
               	movq	%r10, 0x98(%rsp)
               	movq	0x110(%rbp), %r10
               	movq	%r10, 0xa0(%rsp)
               	movq	0x118(%rbp), %r10
               	movq	%r10, 0xa8(%rsp)
               	movq	0x120(%rbp), %r10
               	movq	%r10, 0xb0(%rsp)
               	movq	0x128(%rbp), %r10
               	movq	%r10, 0xb8(%rsp)
               	leaq	0x40(%rsp), %rax
               	andq	$0x1f, %rax
               	leaq	(%rsp), %r10
               	andq	$0x3f, %r10
               	addq	%rax, %r10
               	leaq	0x60(%rsp), %rax
               	andq	$0x1f, %rax
               	addq	%r10, %rax
               	cmpq	$0x1, %rdi
               	setne	%dil
               	movzbq	%dil, %rdi
               	addq	%rdi, %rax
               	cmpq	$0x2, %rsi
               	setne	%sil
               	movzbq	%sil, %rsi
               	addq	%rsi, %rax
               	cmpq	$0x3, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x4, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rax
               	cmpq	$0x5, %r8
               	setne	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rax
               	cmpq	$0x6, %r9
               	setne	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	negq	%rax
               	leave
               	retq
               	movl	0x3c(%rsp), %eax
               	movl	(%rsp), %ecx
               	addl	$0xf, %ecx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movswq	0xa6(%rsp), %rax
               	movsbq	0x60(%rsp), %rcx
               	imull	$0x13, %ecx, %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movq	$-0x64, %rax
               	leave
               	retq
               	imulq	$0xa, 0x40(%rsp), %rax
               	addq	0x48(%rsp), %rax
               	imulq	$0xa, %rax, %rax
               	addq	0x50(%rsp), %rax
               	imulq	$0xa, %rax, %rax
               	addq	0x58(%rsp), %rax
               	movsbq	0x10(%rbp), %rcx
               	addq	%rcx, %rax
               	imull	$0xa, 0x50(%rbp), %ecx
               	movslq	%ecx, %rcx
               	addq	%rcx, %rax
               	imull	$0x64, (%rsp), %ecx
               	movslq	%ecx, %rcx
               	addq	%rcx, %rax
               	movsbq	0x60(%rsp), %rcx
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	addq	%rcx, %rax
               	movswq	0x130(%rbp), %rcx
               	imulq	$0x2710, %rcx, %rcx     # imm = 0x2710
               	addq	%rcx, %rax
               	leave
               	retq

<unnamed>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xe0, %rsp
               	movq	%rdi, -0xe0(%rbp)
               	movq	%rsi, -0xd8(%rbp)
               	movq	%rdx, -0xd0(%rbp)
               	movq	%rcx, -0xc8(%rbp)
               	movq	%r8, -0xc0(%rbp)
               	movq	%r9, -0xb8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xb0(%rbp)
               	movups	%xmm1, -0xa0(%rbp)
               	movups	%xmm2, -0x90(%rbp)
               	movups	%xmm3, -0x80(%rbp)
               	movups	%xmm4, -0x70(%rbp)
               	movups	%xmm5, -0x60(%rbp)
               	movups	%xmm6, -0x50(%rbp)
               	movups	%xmm7, -0x40(%rbp)
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x20, %rsp
               	andq	$-0x20, %rsp
               	xorl	%eax, %eax
               	leaq	-0x18(%rbp), %rcx
               	leaq	-0xe0(%rbp), %rdx
               	movl	$0x8, (%rcx)
               	movl	$0x30, 0x4(%rcx)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rcx)
               	leaq	-0xe0(%rbp), %r10
               	movq	%r10, 0x10(%rcx)
               	movq	%rax, %rdx
               	cmpl	-0xe0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movq	0x8(%r11), %r10
               	addq	$0x1f, %r10
               	andq	$-0x20, %r10
               	movq	%r10, 0x8(%r11)
               	addq	$0x20, 0x8(%r11)
               	movq	%r10, %rcx
               	movq	(%rcx), %rsi
               	movq	0x8(%rcx), %rdi
               	movq	0x10(%rcx), %r8
               	movq	0x18(%rcx), %r9
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rcx
               	movslq	(%rcx), %r10
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r14
               	movq	0x8(%r14), %r11
               	addq	$0x1f, %r11
               	andq	$-0x20, %r11
               	movq	%r11, 0x8(%r14)
               	addq	$0x20, 0x8(%r14)
               	movq	%r11, %rcx
               	leaq	(%rsp), %r11
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%r11)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%r11)
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r14
               	movq	0x8(%r14), %r11
               	addq	$0x3f, %r11
               	andq	$-0x40, %r11
               	movq	%r11, 0x8(%r14)
               	addq	$0x40, 0x8(%r14)
               	movq	%r11, %rcx
               	movl	(%rcx), %r11d
               	movl	0x3c(%rcx), %ebx
               	leaq	-0x18(%rbp), %rcx
               	movq	%r10, -0x30(%rbp)
               	movq	%rcx, %r10
               	movl	0x4(%r10), %r14d
               	cmpq	$0xb0, %r14
               	jae	<addr>
               	addq	0x10(%r10), %r14
               	addl	$0x10, 0x4(%r10)
               	jmp	<addr>
               	movq	0x8(%r10), %r14
               	addq	$0x8, 0x8(%r10)
               	movq	%r14, %rcx
               	movsd	(%rcx), %xmm0
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r10
               	movq	0x8(%r10), %r14
               	addq	$0x1f, %r14
               	andq	$-0x20, %r14
               	movq	%r14, 0x8(%r10)
               	addq	$0x60, 0x8(%r10)
               	movq	%r14, %rcx
               	movzbq	(%rcx), %r14
               	movzwq	0x46(%rcx), %rcx
               	imulq	$0x7, %rdx, %rdx
               	imulq	$0xa, %rsi, %rsi
               	addq	%rdi, %rsi
               	imulq	$0xa, %rsi, %rsi
               	addq	%r8, %rsi
               	imulq	$0xa, %rsi, %rsi
               	addq	%r9, %rsi
               	addq	%rsi, %rdx
               	movq	-0x30(%rbp), %r10
               	addq	%r10, %rdx
               	xorps	%xmm1, %xmm1
               	movss	(%rsp), %xmm2
               	addss	%xmm2, %xmm1
               	movss	0x4(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x8(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0xc(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x10(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x14(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x18(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	movss	0x1c(%rsp), %xmm2
               	vfmadd132ss	<rip>, %xmm2, %xmm1 # xmm1 = (xmm1 * mem) + xmm2
               	cvttss2si	%xmm1, %rsi
               	addq	%rsi, %rdx
               	movslq	%r11d, %rsi
               	addq	%rsi, %rdx
               	movslq	%ebx, %rsi
               	addq	%rsi, %rdx
               	cvttsd2si	%xmm0, %rsi
               	addq	%rsi, %rdx
               	movsbq	%r14b, %rsi
               	addq	%rsi, %rdx
               	movswq	%cx, %rcx
               	addq	%rcx, %rdx
               	incl	%eax
               	cmpl	-0xe0(%rbp), %eax
               	jl	<addr>
               	imulq	$0xa, %rdx, %rax
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rcx
               	movslq	(%rcx), %rcx
               	addq	%rcx, %rax
               	leaq	-0x18(%rbp), %rcx
               	leaq	-0xf0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq

<deeper>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x30, %rsp
               	subq	$0x20, %rsp
               	andq	$-0x20, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	movslq	%edi, %rdi
               	leaq	-0x18(%rbp), %rax
               	addq	%rdi, %rax
               	movb	%dil, (%rax)
               	testl	%edi, %edi
               	je	<addr>
               	leal	%cs:-0x1(%rdi), %eax
               	leaq	(%rsp), %r9
               	movq	%rdi, -0x28(%rbp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rax, %rdi
               	callq	<addr>
               	addq	$0x20, %rsp
               	movq	-0x28(%rbp), %rdi
               	leaq	-0x18(%rbp), %rcx
               	addq	%rdi, %rcx
               	movsbq	(%rcx), %rcx
               	addq	%rcx, %rax
               	leave
               	retq
               	leaq	(%rsp), %r9
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movl	$0x7, %edi
               	callq	<addr>
               	addq	$0x20, %rsp
               	leave
               	retq

<after_alloca>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%rbx
               	pushq	%r15
               	pushq	%r14
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	movq	%rsp, %rbx
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rbx)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rbx)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rbx)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rbx)
               	movslq	%edi, %r15
               	movq	%r15, %r11
               	addq	$0x1f, %r11
               	andq	$-0x20, %r11
               	movq	%rsp, %r14
               	subq	%r11, %r14
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r14, %rsp
               	xorl	%eax, %eax
               	cmpl	$0x40, %r15d
               	jl	<addr>
               	movq	%r15, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %edx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %ymm1
               	leaq	(%r14,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	vpaddb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vzeroupper
               	nop
               	cmpl	%r15d, %eax
               	jge	<addr>
               	movb	%al, (%r14,%rax)
               	incq	%rax
               	cmpl	%r15d, %eax
               	jl	<addr>
               	movq	%rbx, %r9
               	leal	-0x1(%r15), %eax
               	movslq	%eax, %rax
               	movsbq	(%r14,%rax), %rdi
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	addq	$0x20, %rsp
               	leal	0x9(%r15), %ecx
               	movslq	%ecx, %rcx
               	movq	%rcx, %r11
               	addq	$0x1f, %r11
               	andq	$-0x20, %r11
               	movq	%rsp, %rcx
               	subq	%r11, %rcx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rcx, %rsp
               	movb	$0x3, (%rcx)
               	imulq	$0xa, %rax, %r15
               	leaq	0x20(%rbx), %r9
               	movq	$0x3, 0x20(%rbx)
               	movq	$0x4, 0x28(%rbx)
               	movq	$0x5, 0x30(%rbx)
               	movq	$0x6, 0x38(%rbx)
               	movsbq	(%r14), %rdi
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	addq	$0x20, %rsp
               	addq	%r15, %rax
               	leaq	-0x30(%rbp), %rsp
               	popq	%r14
               	popq	%r15
               	popq	%rbx
               	leave
               	retq

<last>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x50(%rbp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x58(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x60(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x68(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	movslq	%edi, %rdi
               	imulq	$0xa, (%rsp), %rax
               	addq	0x8(%rsp), %rax
               	imulq	$0xa, %rax, %rax
               	addq	0x10(%rsp), %rax
               	imulq	$0xa, %rax, %rax
               	addq	0x18(%rsp), %rax
               	imulq	$0x2710, %rax, %rax     # imm = 0x2710
               	imulq	$0xa, 0x20(%rsp), %r10
               	addq	0x28(%rsp), %r10
               	imulq	$0xa, %r10, %r10
               	addq	0x30(%rsp), %r10
               	imulq	$0xa, %r10, %r10
               	addq	0x38(%rsp), %r10
               	addq	%r10, %rax
               	addq	%rdi, %rax
               	addq	%rsi, %rax
               	addq	%rdx, %rax
               	addq	%rcx, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	movq	%rax, %rdx
               	addq	0x30(%rbp), %rdx
               	leaq	(%rsp), %rax
               	andl	$0x1f, %eax
               	leaq	0x20(%rsp), %rcx
               	andl	$0x1f, %ecx
               	addl	%ecx, %eax
               	imull	$0x5f5e100, %eax, %eax  # imm = 0x5F5E100
               	movslq	%eax, %rax
               	addq	%rdx, %rax
               	leave
               	retq

<tail>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x50(%rbp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x58(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x60(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x68(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	leaq	%cs:(%rsp), %rax
               	addq	$0x1, (%rsp)
               	testl	%edi, %edi
               	je	<addr>
               	decl	%edi
               	leaq	0x20(%rsp), %rbx
               	movq	0x30(%rbp), %r14
               	subq	$0x60, %rsp
               	movq	%r14, 0x20(%rsp)
               	movq	%rbx, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	callq	<addr>
               	addq	$0x60, %rsp
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%rbp
               	retq
               	movq	0x30(%rbp), %rbx
               	leaq	0x20(%rsp), %r14
               	subq	$0x60, %rsp
               	movq	%rbx, 0x20(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%r14, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	callq	<addr>
               	addq	$0x60, %rsp
               	leaq	-0x10(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%rbp
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x190, %rsp            # imm = 0x190
               	subq	$0x2c0, %rsp            # imm = 0x2C0
               	andq	$-0x40, %rsp
               	movl	$0x3f800000, 0x160(%rsp) # imm = 0x3F800000
               	movl	$0x40000000, 0x164(%rsp) # imm = 0x40000000
               	movl	$0x40400000, 0x168(%rsp) # imm = 0x40400000
               	movl	$0x40800000, 0x16c(%rsp) # imm = 0x40800000
               	movl	$0x40a00000, 0x170(%rsp) # imm = 0x40A00000
               	movl	$0x40c00000, 0x174(%rsp) # imm = 0x40C00000
               	movl	$0x40e00000, 0x178(%rsp) # imm = 0x40E00000
               	movl	$0x41000000, 0x17c(%rsp) # imm = 0x41000000
               	movl	$0x40400000, 0x100(%rsp) # imm = 0x40400000
               	movl	$0x40800000, 0x104(%rsp) # imm = 0x40800000
               	movl	$0x40a00000, 0x108(%rsp) # imm = 0x40A00000
               	movl	$0x40c00000, 0x10c(%rsp) # imm = 0x40C00000
               	movl	$0x40e00000, 0x110(%rsp) # imm = 0x40E00000
               	movl	$0x41000000, 0x114(%rsp) # imm = 0x41000000
               	movl	$0x41100000, 0x118(%rsp) # imm = 0x41100000
               	movl	$0x41200000, 0x11c(%rsp) # imm = 0x41200000
               	xorps	%xmm0, %xmm0
               	movss	0x100(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0x104(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x108(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x10c(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x110(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x114(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x118(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x11c(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	vaddss	<rip>, %xmm0, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vaddss	<rip>, %xmm0, %xmm14
               	movsd	%xmm14, -0x148(%rbp)
               	leaq	0x160(%rsp), %rax
               	leaq	0x100(%rsp), %r9
               	movsd	<rip>, %xmm0
               	subq	$0x40, %rsp
               	movq	%xmm0, %r10
               	movq	%r10, 0x20(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rax, %r10
               	vmovups	(%r10), %ymm0
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm1
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm2
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm3
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm4
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm5
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm6
               	movq	%rax, %r10
               	vmovups	(%r10), %ymm7
               	callq	<addr>
               	addq	$0x40, %rsp
               	movsd	-0x148(%rbp), %xmm15
               	ucomiss	%xmm15, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	leave
               	retq
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, -0x140(%rbp)
               	leaq	0x160(%rsp), %rax
               	leaq	0x100(%rsp), %r9
               	movsd	<rip>, %xmm0
               	movq	-0x140(%rbp), %rcx
               	subq	$0x40, %rsp
               	movq	%xmm0, %r10
               	movq	%r10, 0x20(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rax, %r10
               	vmovups	(%r10), %ymm0
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm1
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm2
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm3
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm4
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm5
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm6
               	movq	%rax, %r10
               	vmovups	(%r10), %ymm7
               	callq	*%rcx
               	addq	$0x40, %rsp
               	movsd	-0x148(%rbp), %xmm15
               	ucomiss	%xmm15, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	leave
               	retq
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movl	$0x5, %edi
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x3039, %rax           # imm = 0x3039
               	je	<addr>
               	movl	$0x3, %eax
               	leave
               	retq
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movl	$0x5, %edi
               	callq	<addr>
               	addq	$0x20, %rsp
               	subq	$0x3038, %rax           # imm = 0x3038
               	movq	%rax, 0x180(%rsp)
               	leaq	0x1(%rax), %rcx
               	movq	%rcx, 0x188(%rsp)
               	leaq	0x2(%rax), %rcx
               	movq	%rcx, 0x190(%rsp)
               	addq	$0x3, %rax
               	movq	%rax, 0x198(%rsp)
               	leaq	0x180(%rsp), %r9
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movl	$0x5, %edi
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x3039, %rax           # imm = 0x3039
               	je	<addr>
               	movl	$0x4, %eax
               	leave
               	retq
               	movl	$0x1, %esi
               	movl	$0x2, %edi
               	movq	%rsi, 0xc0(%rsp)
               	movq	%rdi, 0xc8(%rsp)
               	movq	$0x3, 0xd0(%rsp)
               	movq	$0x4, 0xd8(%rsp)
               	leaq	0xc0(%rsp), %r10
               	movq	%r10, -0x148(%rbp)
               	leaq	(%rsp), %rax
               	movabsq	$0x900000008, %rcx      # imm = 0x900000008
               	movq	%rcx, 0x100(%rsp)
               	movabsq	$0xb0000000a, %rcx      # imm = 0xB0000000A
               	movq	%rcx, 0x108(%rsp)
               	movabsq	$0xd0000000c, %rcx      # imm = 0xD0000000C
               	movq	%rcx, 0x110(%rsp)
               	movabsq	$0xf0000000e, %rcx      # imm = 0xF0000000E
               	movq	%rcx, 0x118(%rsp)
               	movabsq	$0x1100000010, %rcx     # imm = 0x1100000010
               	movq	%rcx, 0x120(%rsp)
               	movabsq	$0x1300000012, %rcx     # imm = 0x1300000012
               	movq	%rcx, 0x128(%rsp)
               	movabsq	$0x1500000014, %rcx     # imm = 0x1500000014
               	movq	%rcx, 0x130(%rsp)
               	movabsq	$0x1700000016, %rcx     # imm = 0x1700000016
               	movq	%rcx, 0x138(%rsp)
               	leaq	0x100(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rcx), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	leaq	(%rsp), %r10
               	movq	%r10, -0x150(%rbp)
               	leaq	0x180(%rsp), %r10
               	leaq	0x100(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movups	%xmm14, 0x50(%rax)
               	movb	$0x3, 0x100(%rsp)
               	xorl	%eax, %eax
               	movl	$0x14, %ecx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %eax
               	vpinsrw	$0x1, %eax, %xmm0, %xmm0
               	movl	$0x2, %eax
               	vpinsrw	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpinsrw	$0x3, %eax, %xmm0, %xmm0
               	movl	$0x4, %eax
               	vpinsrw	$0x4, %eax, %xmm0, %xmm0
               	movl	$0x5, %eax
               	vpinsrw	$0x5, %eax, %xmm0, %xmm0
               	movl	$0x6, %eax
               	vpinsrw	$0x6, %eax, %xmm0, %xmm0
               	movl	$0x7, %eax
               	vpinsrw	$0x7, %eax, %xmm0, %xmm0
               	leaq	0x100(%rsp), %rax
               	leaq	0x20(%rax), %rdx
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movl	$0x8, %r9d
               	vmovd	%r9d, %xmm1
               	vpbroadcastw	%xmm1, %xmm1
               	movl	$0x3, %r9d
               	vmovd	%r9d, %xmm2
               	vpbroadcastw	%xmm2, %xmm2
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpmullw	%xmm2, %xmm0, %xmm3
               	leaq	(%rdx,%rcx), %r9
               	movups	%xmm3, (%r9)
               	vpaddw	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	cmpl	$0x14, %eax
               	jge	<addr>
               	leal	(%rax,%rax,2), %edx
               	movw	%dx, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	leaq	0x100(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r10)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r10)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%r10)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%r10)
               	movups	0x40(%rax), %xmm14
               	movups	%xmm14, 0x40(%r10)
               	movups	0x50(%rax), %xmm14
               	movups	%xmm14, 0x50(%r10)
               	leaq	0x180(%rsp), %rax
               	subq	$0x140, %rsp            # imm = 0x140
               	movq	$0x7, (%rsp)
               	movq	$0x9, 0x40(%rsp)
               	movq	$0x2, 0x120(%rsp)
               	movq	-0x148(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	-0x150(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x80(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x88(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x90(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x98(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0xa0(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0xa8(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0xb0(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0xb8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0xc0(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0xc8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0xd0(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0xd8(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0xe0(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0xe8(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0xf0(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0xf8(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x100(%rsp)
               	movq	0x48(%r10), %r11
               	movq	%r11, 0x108(%rsp)
               	movq	0x50(%r10), %r11
               	movq	%r11, 0x110(%rsp)
               	movq	0x58(%r10), %r11
               	movq	%r11, 0x118(%rsp)
               	xchgq	%rsi, %rdi
               	movl	$0x3, %edx
               	movl	$0x4, %ecx
               	movl	$0x5, %r8d
               	movl	$0x6, %r9d
               	callq	<addr>
               	addq	$0x140, %rsp            # imm = 0x140
               	cmpq	$0x622b, %rax           # imm = 0x622B
               	je	<addr>
               	movl	$0x5, %eax
               	leave
               	retq
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, -0x138(%rbp)
               	movl	$0x1, %edx
               	movl	$0x2, %esi
               	movq	%rdx, 0xc0(%rsp)
               	movq	%rsi, 0xc8(%rsp)
               	movq	$0x3, 0xd0(%rsp)
               	movq	$0x4, 0xd8(%rsp)
               	leaq	0xc0(%rsp), %r10
               	movq	%r10, -0x148(%rbp)
               	leaq	(%rsp), %rax
               	movabsq	$0x900000008, %rcx      # imm = 0x900000008
               	movq	%rcx, 0x100(%rsp)
               	movabsq	$0xb0000000a, %rcx      # imm = 0xB0000000A
               	movq	%rcx, 0x108(%rsp)
               	movabsq	$0xd0000000c, %rcx      # imm = 0xD0000000C
               	movq	%rcx, 0x110(%rsp)
               	movabsq	$0xf0000000e, %rcx      # imm = 0xF0000000E
               	movq	%rcx, 0x118(%rsp)
               	movabsq	$0x1100000010, %rcx     # imm = 0x1100000010
               	movq	%rcx, 0x120(%rsp)
               	movabsq	$0x1300000012, %rcx     # imm = 0x1300000012
               	movq	%rcx, 0x128(%rsp)
               	movabsq	$0x1500000014, %rcx     # imm = 0x1500000014
               	movq	%rcx, 0x130(%rsp)
               	movabsq	$0x1700000016, %rcx     # imm = 0x1700000016
               	movq	%rcx, 0x138(%rsp)
               	leaq	0x100(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rcx), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	leaq	(%rsp), %r10
               	movq	%r10, -0x150(%rbp)
               	leaq	0x180(%rsp), %r10
               	leaq	0x100(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movups	%xmm14, 0x50(%rax)
               	movb	$0x3, 0x100(%rsp)
               	xorl	%eax, %eax
               	movl	$0x14, %ecx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %eax
               	vpinsrw	$0x1, %eax, %xmm0, %xmm0
               	movl	$0x2, %eax
               	vpinsrw	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpinsrw	$0x3, %eax, %xmm0, %xmm0
               	movl	$0x4, %eax
               	vpinsrw	$0x4, %eax, %xmm0, %xmm0
               	movl	$0x5, %eax
               	vpinsrw	$0x5, %eax, %xmm0, %xmm0
               	movl	$0x6, %eax
               	vpinsrw	$0x6, %eax, %xmm0, %xmm0
               	movl	$0x7, %eax
               	vpinsrw	$0x7, %eax, %xmm0, %xmm0
               	leaq	0x100(%rsp), %rax
               	leaq	0x20(%rax), %rdi
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movl	$0x8, %r9d
               	vmovd	%r9d, %xmm1
               	vpbroadcastw	%xmm1, %xmm1
               	movl	$0x3, %r9d
               	vmovd	%r9d, %xmm2
               	vpbroadcastw	%xmm2, %xmm2
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	vpmullw	%xmm2, %xmm0, %xmm3
               	leaq	(%rdi,%rcx), %r9
               	movups	%xmm3, (%r9)
               	vpaddw	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	cmpl	$0x14, %eax
               	jge	<addr>
               	leal	(%rax,%rax,2), %edi
               	movw	%di, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	leaq	0x100(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r10)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r10)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%r10)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%r10)
               	movups	0x40(%rax), %xmm14
               	movups	%xmm14, 0x40(%r10)
               	movups	0x50(%rax), %xmm14
               	movups	%xmm14, 0x50(%r10)
               	leaq	0x180(%rsp), %rax
               	movq	-0x138(%rbp), %r10
               	movq	%r10, -0x158(%rbp)
               	subq	$0x140, %rsp            # imm = 0x140
               	movq	$0x7, (%rsp)
               	movq	$0x9, 0x40(%rsp)
               	movq	$0x2, 0x120(%rsp)
               	movq	-0x148(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	-0x150(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x80(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x88(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x90(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x98(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0xa0(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0xa8(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0xb0(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0xb8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0xc0(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0xc8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0xd0(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0xd8(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0xe0(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0xe8(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0xf0(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0xf8(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x100(%rsp)
               	movq	0x48(%r10), %r11
               	movq	%r11, 0x108(%rsp)
               	movq	0x50(%r10), %r11
               	movq	%r11, 0x110(%rsp)
               	movq	0x58(%r10), %r11
               	movq	%r11, 0x118(%rsp)
               	movq	%rdx, %rdi
               	movl	$0x3, %edx
               	movl	$0x4, %ecx
               	movl	$0x5, %r8d
               	movl	$0x6, %r9d
               	movq	-0x158(%rbp), %r10
               	callq	*%r10
               	addq	$0x140, %rsp            # imm = 0x140
               	cmpq	$0x622b, %rax           # imm = 0x622B
               	je	<addr>
               	movl	$0x6, %eax
               	leave
               	retq
               	leaq	0x160(%rsp), %r9
               	xorps	%xmm0, %xmm0
               	movss	0x160(%rsp), %xmm1
               	addss	%xmm1, %xmm0
               	movss	0x164(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x168(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x16c(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x170(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x174(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x178(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	movss	0x17c(%rsp), %xmm1
               	vfmadd132ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	cvttss2si	%xmm0, %rax
               	leaq	0x540(%rax), %r10
               	movq	%r10, -0x148(%rbp)
               	movl	$0x1, %edx
               	leaq	0xc0(%rsp), %r10
               	movq	%r10, -0x150(%rbp)
               	movq	%rdx, 0xc0(%rsp)
               	movq	$0x2, 0xc8(%rsp)
               	movq	$0x3, 0xd0(%rsp)
               	movq	$0x4, 0xd8(%rsp)
               	leaq	(%rsp), %rax
               	movabsq	$0x300000002, %rcx      # imm = 0x300000002
               	movq	%rcx, 0x100(%rsp)
               	movabsq	$0x500000004, %rcx      # imm = 0x500000004
               	movq	%rcx, 0x108(%rsp)
               	movabsq	$0x700000006, %rcx      # imm = 0x700000006
               	movq	%rcx, 0x110(%rsp)
               	movabsq	$0x900000008, %rcx      # imm = 0x900000008
               	movq	%rcx, 0x118(%rsp)
               	movabsq	$0xb0000000a, %rcx      # imm = 0xB0000000A
               	movq	%rcx, 0x120(%rsp)
               	movabsq	$0xd0000000c, %rcx      # imm = 0xD0000000C
               	movq	%rcx, 0x128(%rsp)
               	movabsq	$0xf0000000e, %rcx      # imm = 0xF0000000E
               	movq	%rcx, 0x130(%rsp)
               	leaq	0x100(%rsp), %rcx
               	movabsq	$0x1100000010, %rsi     # imm = 0x1100000010
               	movq	%rsi, 0x138(%rsp)
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rcx), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	leaq	(%rsp), %r10
               	movq	%r10, -0x158(%rbp)
               	movsd	<rip>, %xmm4
               	leaq	0x180(%rsp), %r10
               	leaq	0x100(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movups	%xmm14, 0x50(%rax)
               	movb	$0x4, 0x100(%rsp)
               	xorl	%eax, %eax
               	movl	$0x14, %ecx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rsi
               	shlq	%rsi
               	leaq	0x100(%rsp), %rcx
               	leaq	0x20(%rcx), %rdi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	movq	%r10, -0x190(%rbp)
               	vpinsrw	$0x1, %r8d, %xmm0, %xmm0
               	movl	$0x2, %r8d
               	vpinsrw	$0x2, %r8d, %xmm0, %xmm0
               	movl	$0x3, %r8d
               	vpinsrw	$0x3, %r8d, %xmm0, %xmm0
               	movl	$0x4, %r8d
               	vpinsrw	$0x4, %r8d, %xmm0, %xmm0
               	movl	$0x5, %r8d
               	vpinsrw	$0x5, %r8d, %xmm0, %xmm0
               	movl	$0x6, %r8d
               	vpinsrw	$0x6, %r8d, %xmm0, %xmm0
               	movl	$0x7, %r8d
               	vpinsrw	$0x7, %r8d, %xmm0, %xmm0
               	movl	$0x8, %r8d
               	vmovd	%r8d, %xmm1
               	vpbroadcastw	%xmm1, %xmm1
               	movl	$0x4, %r8d
               	vmovd	%r8d, %xmm2
               	vpbroadcastw	%xmm2, %xmm2
               	movq	-0x190(%rbp), %r10
               	vpmullw	%xmm2, %xmm0, %xmm3
               	leaq	(%rdi,%rcx), %r8
               	movups	%xmm3, (%r8)
               	vpaddw	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	cmpl	$0x14, %eax
               	jge	<addr>
               	movl	%eax, %esi
               	shll	$0x2, %esi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	leaq	0x100(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r10)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r10)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%r10)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%r10)
               	movups	0x40(%rax), %xmm14
               	movups	%xmm14, 0x40(%r10)
               	movups	0x50(%rax), %xmm14
               	movups	%xmm14, 0x50(%r10)
               	leaq	0x180(%rsp), %rax
               	subq	$0x100, %rsp            # imm = 0x100
               	movq	-0x150(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	-0x158(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x60(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x68(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x70(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x78(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x80(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x88(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x90(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x98(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0xa0(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0xa8(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0xb0(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0xb8(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0xc0(%rsp)
               	movq	0x48(%r10), %r11
               	movq	%r11, 0xc8(%rsp)
               	movq	0x50(%r10), %r11
               	movq	%r11, 0xd0(%rsp)
               	movq	0x58(%r10), %r11
               	movq	%r11, 0xd8(%rsp)
               	movapd	%xmm4, %xmm0
               	movq	%rdx, %rdi
               	movl	$0x5, %esi
               	movl	$0x9, %edx
               	movb	$0x1, %al
               	callq	<addr>
               	addq	$0x100, %rsp            # imm = 0x100
               	movq	-0x148(%rbp), %rcx
               	imulq	$0xa, %rcx, %rcx
               	addq	$0x9, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	leave
               	retq
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, -0x10(%rbp)
               	movl	$0x2, %edx
               	leaq	0x1e0(%rsp), %r9
               	movq	$0x1, 0x1e0(%rsp)
               	movq	%rdx, 0x1e8(%rsp)
               	movq	$0x3, 0x1f0(%rsp)
               	movq	$0x4, 0x1f8(%rsp)
               	leaq	0x160(%rsp), %r10
               	movq	%r10, -0x150(%rbp)
               	leaq	0x80(%rsp), %rax
               	movabsq	$0x300000002, %rcx      # imm = 0x300000002
               	movq	%rcx, 0x100(%rsp)
               	movabsq	$0x500000004, %rcx      # imm = 0x500000004
               	movq	%rcx, 0x108(%rsp)
               	movabsq	$0x700000006, %rcx      # imm = 0x700000006
               	movq	%rcx, 0x110(%rsp)
               	movabsq	$0x900000008, %rcx      # imm = 0x900000008
               	movq	%rcx, 0x118(%rsp)
               	movabsq	$0xb0000000a, %rcx      # imm = 0xB0000000A
               	movq	%rcx, 0x120(%rsp)
               	movabsq	$0xd0000000c, %rcx      # imm = 0xD0000000C
               	movq	%rcx, 0x128(%rsp)
               	movabsq	$0xf0000000e, %rcx      # imm = 0xF0000000E
               	movq	%rcx, 0x130(%rsp)
               	leaq	0x100(%rsp), %rcx
               	movabsq	$0x1100000010, %rsi     # imm = 0x1100000010
               	movq	%rsi, 0x138(%rsp)
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rcx), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	leaq	0x80(%rsp), %r10
               	movq	%r10, -0x158(%rbp)
               	movsd	<rip>, %xmm4
               	leaq	(%rsp), %r10
               	leaq	0x100(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movups	%xmm14, 0x50(%rax)
               	movb	$0x4, 0x100(%rsp)
               	xorl	%eax, %eax
               	movl	$0x14, %ecx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rsi
               	shlq	%rsi
               	leaq	0x100(%rsp), %rcx
               	leaq	0x20(%rcx), %rdi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	movq	%r10, -0x190(%rbp)
               	vpinsrw	$0x1, %r8d, %xmm0, %xmm0
               	movl	$0x2, %r8d
               	vpinsrw	$0x2, %r8d, %xmm0, %xmm0
               	movl	$0x3, %r8d
               	vpinsrw	$0x3, %r8d, %xmm0, %xmm0
               	movl	$0x4, %r8d
               	vpinsrw	$0x4, %r8d, %xmm0, %xmm0
               	movl	$0x5, %r8d
               	vpinsrw	$0x5, %r8d, %xmm0, %xmm0
               	movl	$0x6, %r8d
               	vpinsrw	$0x6, %r8d, %xmm0, %xmm0
               	movl	$0x7, %r8d
               	vpinsrw	$0x7, %r8d, %xmm0, %xmm0
               	movl	$0x8, %r8d
               	vmovd	%r8d, %xmm1
               	vpbroadcastw	%xmm1, %xmm1
               	movl	$0x4, %r8d
               	vmovd	%r8d, %xmm2
               	vpbroadcastw	%xmm2, %xmm2
               	movq	-0x190(%rbp), %r10
               	vpmullw	%xmm2, %xmm0, %xmm3
               	leaq	(%rdi,%rcx), %r8
               	movups	%xmm3, (%r8)
               	vpaddw	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	cmpl	$0x14, %eax
               	jge	<addr>
               	movl	%eax, %esi
               	shll	$0x2, %esi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	leaq	0x100(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r10)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r10)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%r10)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%r10)
               	movups	0x40(%rax), %xmm14
               	movups	%xmm14, 0x40(%r10)
               	movups	0x50(%rax), %xmm14
               	movups	%xmm14, 0x50(%r10)
               	leaq	(%rsp), %r10
               	movq	%r10, -0x160(%rbp)
               	movq	$0x1, 0x200(%rsp)
               	movq	$0x2, 0x208(%rsp)
               	movq	$0x3, 0x210(%rsp)
               	movq	$0x4, 0x218(%rsp)
               	leaq	0x200(%rsp), %r10
               	movq	%r10, -0x168(%rbp)
               	leaq	0x160(%rsp), %r10
               	movq	%r10, -0x170(%rbp)
               	leaq	0xc0(%rsp), %rax
               	movabsq	$0x300000002, %rcx      # imm = 0x300000002
               	movq	%rcx, 0x100(%rsp)
               	movabsq	$0x500000004, %rcx      # imm = 0x500000004
               	movq	%rcx, 0x108(%rsp)
               	movabsq	$0x700000006, %rcx      # imm = 0x700000006
               	movq	%rcx, 0x110(%rsp)
               	movabsq	$0x900000008, %rcx      # imm = 0x900000008
               	movq	%rcx, 0x118(%rsp)
               	movabsq	$0xb0000000a, %rcx      # imm = 0xB0000000A
               	movq	%rcx, 0x120(%rsp)
               	movabsq	$0xd0000000c, %rcx      # imm = 0xD0000000C
               	movq	%rcx, 0x128(%rsp)
               	movabsq	$0xf0000000e, %rcx      # imm = 0xF0000000E
               	movq	%rcx, 0x130(%rsp)
               	movabsq	$0x1100000010, %rcx     # imm = 0x1100000010
               	movq	%rcx, 0x138(%rsp)
               	leaq	0x100(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rcx), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	leaq	0xc0(%rsp), %r10
               	movq	%r10, -0x178(%rbp)
               	movsd	<rip>, %xmm5
               	leaq	0x180(%rsp), %r10
               	leaq	0x100(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movups	%xmm14, 0x50(%rax)
               	movb	$0x4, 0x100(%rsp)
               	xorl	%eax, %eax
               	movl	$0x14, %ecx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %eax
               	vpinsrw	$0x1, %eax, %xmm0, %xmm0
               	movl	$0x2, %eax
               	vpinsrw	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpinsrw	$0x3, %eax, %xmm0, %xmm0
               	movl	$0x4, %eax
               	vpinsrw	$0x4, %eax, %xmm0, %xmm0
               	movl	$0x5, %eax
               	vpinsrw	$0x5, %eax, %xmm0, %xmm0
               	movl	$0x6, %eax
               	vpinsrw	$0x6, %eax, %xmm0, %xmm0
               	movl	$0x7, %eax
               	vpinsrw	$0x7, %eax, %xmm0, %xmm0
               	leaq	0x100(%rsp), %rax
               	leaq	0x20(%rax), %rsi
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movl	$0x8, %r8d
               	vmovd	%r8d, %xmm1
               	vpbroadcastw	%xmm1, %xmm1
               	movl	$0x4, %r8d
               	vmovd	%r8d, %xmm2
               	vpbroadcastw	%xmm2, %xmm2
               	movq	%rax, %rdi
               	shlq	%rdi
               	xorl	%ecx, %ecx
               	vpmullw	%xmm2, %xmm0, %xmm3
               	leaq	(%rsi,%rcx), %r8
               	movups	%xmm3, (%r8)
               	vpaddw	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	cmpl	$0x14, %eax
               	jge	<addr>
               	movl	%eax, %esi
               	shll	$0x2, %esi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	leaq	0x100(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r10)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r10)
               	movups	0x20(%rax), %xmm14
               	movups	%xmm14, 0x20(%r10)
               	movups	0x30(%rax), %xmm14
               	movups	%xmm14, 0x30(%r10)
               	movups	0x40(%rax), %xmm14
               	movups	%xmm14, 0x40(%r10)
               	movups	0x50(%rax), %xmm14
               	movups	%xmm14, 0x50(%r10)
               	leaq	0x180(%rsp), %rax
               	movq	-0x10(%rbp), %r8
               	subq	$0x200, %rsp            # imm = 0x200
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	-0x150(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	-0x158(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x60(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x68(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x70(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x78(%rsp)
               	movq	-0x160(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x80(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x88(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x90(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x98(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0xa0(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0xa8(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0xb0(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0xb8(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0xc0(%rsp)
               	movq	0x48(%r10), %r11
               	movq	%r11, 0xc8(%rsp)
               	movq	0x50(%r10), %r11
               	movq	%r11, 0xd0(%rsp)
               	movq	0x58(%r10), %r11
               	movq	%r11, 0xd8(%rsp)
               	movq	-0x168(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0xe0(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0xe8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0xf0(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0xf8(%rsp)
               	movq	-0x170(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x100(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x108(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x110(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x118(%rsp)
               	movq	-0x178(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x140(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x148(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x150(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x158(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x160(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x168(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x170(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x178(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x180(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x188(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x190(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x198(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x1a0(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x1a8(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x1b0(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x1b8(%rsp)
               	movq	0x40(%r10), %r11
               	movq	%r11, 0x1c0(%rsp)
               	movq	0x48(%r10), %r11
               	movq	%r11, 0x1c8(%rsp)
               	movq	0x50(%r10), %r11
               	movq	%r11, 0x1d0(%rsp)
               	movq	0x58(%r10), %r11
               	movq	%r11, 0x1d8(%rsp)
               	movapd	%xmm4, %xmm0
               	movapd	%xmm5, %xmm1
               	movq	%rdx, %rdi
               	movl	$0x5, %esi
               	movl	$0x5, %edx
               	movl	$0x8, %ecx
               	movb	$0x2, %al
               	callq	*%r8
               	addq	$0x200, %rsp            # imm = 0x200
               	movq	-0x148(%rbp), %rcx
               	imulq	$0x50, %rcx, %rcx
               	addq	$0x8, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	leave
               	retq
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	xorl	%edi, %edi
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x303b, %rax           # imm = 0x303B
               	je	<addr>
               	movl	$0x9, %eax
               	leave
               	retq
               	movl	$0x1, %edi
               	leaq	0x100(%rsp), %r9
               	movq	%rdi, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x303c, %rax           # imm = 0x303C
               	jne	<addr>
               	movl	$0x2, %edi
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	%rdi, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x303e, %rax           # imm = 0x303E
               	jne	<addr>
               	movl	$0x3, %edi
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	%rdi, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x3041, %rax           # imm = 0x3041
               	jne	<addr>
               	movl	$0x4, %edi
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	%rdi, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x3045, %rax           # imm = 0x3045
               	jne	<addr>
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movl	$0x5, %edi
               	callq	<addr>
               	addq	$0x20, %rsp
               	cmpq	$0x304a, %rax           # imm = 0x304A
               	jne	<addr>
               	movl	$0x1, %ecx
               	leaq	0x100(%rsp), %r9
               	movq	$0x1, 0x100(%rsp)
               	movq	$0x2, 0x108(%rsp)
               	movq	$0x3, 0x110(%rsp)
               	movq	$0x4, 0x118(%rsp)
               	movq	%rcx, -0x180(%rbp)
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rcx, %rdi
               	callq	<addr>
               	addq	$0x20, %rsp
               	movq	%cs:-0x180(%rbp), %rcx
               	leaq	0x3034(%rcx), %rdx
               	decq	%rdx
               	imulq	$0xa, %rdx, %rdx
               	addq	$0x8700, %rdx           # imm = 0x8700
               	cmpq	%rdx, %rax
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x28, %ecx
               	jl	<addr>
               	xorl	%edi, %edi
               	leaq	0x180(%rsp), %rax
               	movl	$0x1, %esi
               	movq	%rsi, 0x180(%rsp)
               	movl	$0x2, %edx
               	movq	%rdx, 0x188(%rsp)
               	movl	$0x3, %ecx
               	movq	%rcx, 0x190(%rsp)
               	movl	$0x4, %r8d
               	movq	%r8, 0x198(%rsp)
               	movq	%rcx, 0x100(%rsp)
               	movq	$0x4, 0x108(%rsp)
               	movq	$0x5, 0x110(%rsp)
               	movq	$0x6, 0x118(%rsp)
               	leaq	0x100(%rsp), %r9
               	movq	%rdi, -0x180(%rbp)
               	subq	$0x60, %rsp
               	movq	$0x6, 0x20(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	movl	$0x5, %r9d
               	callq	<addr>
               	addq	$0x60, %rsp
               	movq	%rax, -0x148(%rbp)
               	movq	-0x180(%rbp), %rdi
               	movq	%rdi, %rcx
               	andq	$0x1, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x220(%rsp), %rax
               	movq	$0x3, 0x220(%rsp)
               	movq	$0x4, 0x228(%rsp)
               	movq	$0x5, 0x230(%rsp)
               	movq	$0x6, 0x238(%rsp)
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	$0x1, 0x260(%rsp)
               	movq	$0x2, 0x268(%rsp)
               	movq	$0x3, 0x270(%rsp)
               	movq	$0x4, 0x278(%rsp)
               	leaq	0x260(%rsp), %rcx
               	movq	%rdi, -0x180(%rbp)
               	subq	$0x60, %rsp
               	movq	$0x6, 0x20(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x58(%rsp)
               	xorl	%edi, %edi
               	movl	$0x1, %esi
               	movl	$0x2, %edx
               	movl	$0x3, %ecx
               	movl	$0x4, %r8d
               	movl	$0x5, %r9d
               	callq	<addr>
               	addq	$0x60, %rsp
               	movq	%cs:-0x180(%rbp), %rdi
               	leaq	0x2(%rdi), %rcx
               	shrq	%rcx
               	imulq	$0x989680, %rcx, %rcx   # imm = 0x989680
               	addq	%rax, %rcx
               	leaq	0x1(%rdi), %rax
               	shrq	%rax
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rcx, %rax
               	movq	%rax, %r10
               	movq	-0x148(%rbp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	jmp	<addr>
               	movq	$0x3, 0x280(%rsp)
               	movq	$0x4, 0x288(%rsp)
               	movq	$0x5, 0x290(%rsp)
               	movq	$0x6, 0x298(%rsp)
               	leaq	0x280(%rsp), %rcx
               	jmp	<addr>
               	leaq	0x240(%rsp), %rax
               	movq	$0x1, 0x240(%rsp)
               	movq	$0x2, 0x248(%rsp)
               	movq	$0x3, 0x250(%rsp)
               	movq	$0x4, 0x258(%rsp)
               	jmp	<addr>
               	incq	%rdi
               	cmpl	$0x4, %edi
               	jl	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	leal	0x14(%rdi), %eax
               	leave
               	retq
               	movl	$0xa, %eax
               	leave
               	retq
