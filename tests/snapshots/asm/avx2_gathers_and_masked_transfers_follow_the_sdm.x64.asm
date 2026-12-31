
avx2_gathers_and_masked_transfers_follow_the_sdm.x64:	file format elf64-x86-64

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

<_mm_mask_i32gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, %cs:-0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i32gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm0, 0x60(%rsp)
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i64gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vmovq	<rip>, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%xmm0, 0x20(%rsp)
               	vmovups	%xmm2, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, (%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm256_i64gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%xmm14, 0x20(%rsp)
               	vmovups	%xmm1, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm_mask_i64gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i64gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i32gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, %cs:-0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i32gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm0, 0x60(%rsp)
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i64gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vmovq	<rip>, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%xmm0, 0x20(%rsp)
               	vmovups	%xmm2, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, (%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm256_i64gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%xmm14, 0x20(%rsp)
               	vmovups	%xmm1, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm_mask_i64gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i64gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<prepare>:
               	subq	$0x38, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%r9, 0x40(%rsp)
               	movslq	%r8d, %r12
               	movq	%rcx, %r14
               	movslq	%edx, %rbp
               	movq	%rsi, 0x48(%rsp)
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rbx)
               	movups	%xmm14, 0x10(%rbx)
               	movups	%xmm14, 0x20(%rbx)
               	movups	%xmm14, 0x30(%rbx)
               	movups	%xmm14, 0x40(%rbx)
               	movups	%xmm14, 0x50(%rbx)
               	movups	%xmm14, 0x60(%rbx)
               	movups	%xmm14, 0x70(%rbx)
               	movabsq	$0x2545f4914f6cdd1d, %rdx # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x40(%rbx,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x41(%rbx,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x42(%rbx,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x43(%rbx,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	xorl	%r15d, %r15d
               	movl	%ebp, %eax
               	shll	$0x3, %eax
               	decl	%eax
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r10
               	movq	%r10, 0x38(%rsp)
               	cmpl	0x48(%rsp), %r15d
               	jge	<addr>
               	movl	$0x1, %r13d
               	cmpl	$0x0, 0x40(%rsp)
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x3e, %rax
               	testl	%eax, %eax
               	setne	%r13b
               	movzbq	%r13b, %r13
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f8, %eax            # imm = 0x1F8
               	cltd
               	idivl	%r12d
               	movslq	%eax, %rcx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rsi
               	movq	%rcx, %rdi
               	shlq	%rdi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	subq	%rcx, %rdx
               	movl	%r14d, %ecx
               	imull	%r15d, %ecx
               	xorl	%eax, %eax
               	cmpl	%r14d, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edi
               	movslq	%edi, %rdi
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rdx, %r10
               	movb	%r10b, (%rbx,%rdi)
               	incl	%eax
               	cmpl	%r14d, %eax
               	jl	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	movq	0x38(%rsp), %rcx
               	movl	%ebp, %edi
               	imull	%r15d, %edi
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%rdi,%rax), %r10d
               	movslq	%r10d, %r10
               	movl	%eax, %r11d
               	shll	$0x3, %r11d
               	movslq	%r11d, %r11
               	shrxq	%r11, %rcx, %r11
               	movb	%r11b, 0x20(%rbx,%r10)
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	movq	%rdx, %rax
               	imulq	%r12, %rax
               	movq	$0x0, 0x58(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x200, %rcx            # imm = 0x200
               	leaq	(%rcx,%rax), %rsi
               	movq	%rbp, %rdx
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	movq	0x58(%rsp), %rdx
               	movl	%ebp, %ecx
               	imull	%r15d, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edi
               	movslq	%edi, %rdi
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rdx, %r10
               	movb	%r10b, 0x60(%rbx,%rdi)
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	0x40(%rbx), %rax
               	movq	$0x0, 0x58(%rsp)
               	movl	%ebp, %ecx
               	imull	%r15d, %ecx
               	movslq	%ecx, %rcx
               	leaq	(%rax,%rcx), %rsi
               	movq	%rbp, %rdx
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	movq	0x58(%rsp), %rdx
               	jmp	<addr>
               	movl	$0x7f, %ecx
               	jmp	<addr>
               	movl	$0x10000000, %edx       # imm = 0x10000000
               	jmp	<addr>
               	incl	%r15d
               	cmpl	0x48(%rsp), %r15d
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x38, %rsp
               	retq

<check_gathers>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x90, %rsp
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movq	%rdi, %r14
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x20(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	xorl	%ebx, %ebx
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	%cs:-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x20(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%cs:-0x88(%rbp), %rdi
               	movq	%rdi, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x20(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, (%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	leaq	0x20(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x40(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x60(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	vmovups	0x20(%rsp), %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x20(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x20(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x20(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, (%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	leaq	0x20(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x40(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x60(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	vmovups	0x20(%rsp), %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	%cs:0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%cs:-0x88(%rbp), %rdi
               	movq	%rdi, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	%cs:-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0x20(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%cs:0x60(%rsp,%rax,4), %edx
               	movl	%edx, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	%cs:-0x88(%rbp), %r10
               	movslq	0x20(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edx
               	movl	%edx, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0x20(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x60(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0x20(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movq	(%rdx), %r11
               	movq	%r11, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, (%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	leaq	0x20(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x88(%rbp)
               	cmpq	$0x0, 0x40(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0x60(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movq	(%rdx), %r11
               	movq	%r11, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	vmovups	0x20(%rsp), %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edx
               	movl	%edx, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0x20(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x20(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x60(%rsp,%rax,4), %edx
               	movl	%edx, -0x88(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0x20(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %xmm0
               	vmovups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%xmm2, 0x60(%rsp)
               	vmovups	%xmm0, (%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	vmovups	%xmm1, 0x20(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	%cs:0x60(%rsp,%rax,8), %rdx
               	movq	%rdx, %cs:-0x88(%rbp)
               	cmpq	$0x0, (%rsp,%rax,8)
               	jge	<addr>
               	leaq	%cs:-0x88(%rbp), %r10
               	movslq	0x20(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movq	(%rdx), %r11
               	movq	%r11, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	vmovups	0x40(%rsp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rax
               	movq	(%rax), %rcx
               	movq	0x8(%rax), %rdx
               	movq	0x10(%rax), %rsi
               	movq	0x18(%rax), %rax
               	xorq	-0x20(%rbp), %rcx
               	xorq	-0x18(%rbp), %rdx
               	orq	%rdx, %rcx
               	xorq	-0x10(%rbp), %rsi
               	orq	%rsi, %rcx
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%rbx, %rax
               	leaq	-0xa0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovq	<rip>, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	vzeroupper
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovq	<rip>, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>

<check_masked_moves>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x158, %rsp            # imm = 0x158
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x200, %rsp            # imm = 0x200
               	andq	$-0x20, %rsp
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0xa0(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x80(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x7f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x7e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x7d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x60(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x5f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x5e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x5d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	xorl	%r12d, %r12d
               	movl	$0x4, %ebx
               	movl	$0x10, %r13d
               	xorl	%r15d, %r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jge	<addr>
               	movl	%ebx, %ecx
               	imull	%r15d, %ecx
               	leal	(%rcx,%rbx), %edx
               	decl	%edx
               	movslq	%edx, %rdx
               	testb	$-0x80, -0x60(%rbp,%rdx)
               	je	<addr>
               	leaq	-0xa0(%rbp), %rax
               	movq	$0x0, -0xa8(%rbp)
               	movslq	%ecx, %rcx
               	leaq	(%rax,%rcx), %rsi
               	movq	%rbx, %rdx
               	leaq	-0xa8(%rbp), %rdi
               	callq	<addr>
               	movq	-0xa8(%rbp), %rdx
               	movl	%ebx, %esi
               	imull	%r15d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %edi
               	movslq	%edi, %rdi
               	movl	%ecx, %r8d
               	shll	$0x3, %r8d
               	movslq	%r8d, %r8
               	shrxq	%r8, %rdx, %r8
               	movb	%r8b, -0x40(%rbp,%rdi)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jl	<addr>
               	vmovups	-0x60(%rbp), %xmm14
               	vmovups	%xmm14, -0x100(%rbp)
               	vmovups	-0x60(%rbp), %ymm14
               	vmovups	%ymm14, -0x120(%rbp)
               	vmovups	-0x80(%rbp), %xmm14
               	vmovups	%xmm14, -0x130(%rbp)
               	vmovups	-0x80(%rbp), %ymm14
               	vmovups	%ymm14, -0x150(%rbp)
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x100(%rbp), %xmm14
               	vmovups	%xmm14, 0x180(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	-0xe8(%rbp), %edi
               	movl	%edi, 0x190(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%ecx, -0xe8(%rbp)
               	cmpl	$0x0, 0x180(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0xe8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	vmovups	0x190(%rsp), %xmm0
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x100(%rbp), %xmm14
               	vmovups	%xmm14, 0x1a0(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	-0xe0(%rbp), %edi
               	movl	%edi, 0x1b0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%ecx, -0xe0(%rbp)
               	nopl	(%rax,%rax)
               	cmpl	$0x0, 0x1a0(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0xe0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	vmovups	0x1b0(%rsp), %xmm1
               	vmovq	%xmm0, %rcx
               	xorq	-0x40(%rbp), %rcx
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x38(%rbp), %rax
               	orq	%rax, %rcx
               	movl	$0x1, %eax
               	testq	%rcx, %rcx
               	jne	<addr>
               	vmovq	%xmm1, %rax
               	xorq	%cs:-0x40(%rbp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	%cs:-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %r12
               	xorl	%r15d, %r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jge	<addr>
               	movl	%ebx, %ecx
               	imull	%r15d, %ecx
               	leal	(%rcx,%rbx), %edx
               	decl	%edx
               	movslq	%edx, %rdx
               	testb	$-0x80, -0x60(%rbp,%rdx)
               	je	<addr>
               	leaq	-0x80(%rbp), %rax
               	movq	$0x0, -0xa8(%rbp)
               	movslq	%ecx, %rcx
               	leaq	(%rax,%rcx), %rsi
               	movq	%rbx, %rdx
               	leaq	-0xa8(%rbp), %rdi
               	vzeroupper
               	callq	<addr>
               	movq	-0xa8(%rbp), %rdx
               	movl	%ebx, %esi
               	imull	%r15d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %edi
               	movslq	%edi, %rdi
               	movl	%ecx, %r8d
               	shll	$0x3, %r8d
               	movslq	%r8d, %r8
               	shrxq	%r8, %rdx, %r8
               	movb	%r8b, -0x40(%rbp,%rdi)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	leaq	-0xa0(%rbp), %rax
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jl	<addr>
               	xorl	%r14d, %r14d
               	leaq	-0x20(%rbp), %rax
               	leaq	(%rax,%r13), %r15
               	jmp	<addr>
               	orq	%rcx, %r12
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jge	<addr>
               	leaq	-0x20(%rbp), %rax
               	leaq	-0xa0(%rbp), %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	nopl	(%rax)
               	testq	%r14, %r14
               	je	<addr>
               	vmovups	-0x100(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x20(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x1c(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x18(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, %cs:-0x14(%rbp)
               	movq	%r13, %rdx
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0xa0(%rbp), %rax
               	leaq	(%rax,%r13), %rsi
               	movl	$0x20, %edx
               	subq	%r13, %rdx
               	movq	%r15, %rdi
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	jmp	<addr>
               	vmovups	-0x100(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x20(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x1c(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x18(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x14(%rbp)
               	jmp	<addr>
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	nop
               	testq	%r14, %r14
               	je	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x100(%rsp)
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	%ymm14, 0x120(%rsp)
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x0, 0x100(%rsp,%rcx,4)
               	jge	<addr>
               	movl	0x120(%rsp,%rcx,4), %edx
               	movl	%edx, -0x20(%rbp,%rcx,4)
               	jmp	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x140(%rsp)
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	%ymm14, 0x160(%rsp)
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	cmpl	$0x0, 0x140(%rsp,%rcx,4)
               	jge	<addr>
               	movl	%cs:0x160(%rsp,%rcx,4), %edx
               	movl	%edx, -0x20(%rbp,%rcx,4)
               	jmp	<addr>
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	vmovups	-0x100(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	nop
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, -0x20(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, %cs:-0x18(%rbp)
               	jmp	<addr>
               	vmovups	-0x100(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, -0x20(%rbp)
               	vmovups	-0x100(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x130(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, -0x18(%rbp)
               	jmp	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	movq	%rax, -0x20(%rbp)
               	vmovups	-0x120(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, -0x18(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, -0x10(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, -0x8(%rbp)
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	movq	%rax, -0x20(%rbp)
               	vmovups	-0x120(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, -0x18(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, %cs:-0x10(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, -0x8(%rbp)
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, (%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	-0xd8(%rbp), %edi
               	movl	%edi, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%ecx, -0xd8(%rbp)
               	cmpl	$0x0, (%rsp,%rax,4)
               	jge	<addr>
               	leaq	%cs:-0xd8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	vmovups	0x20(%rsp), %ymm0
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x40(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	-0xd0(%rbp), %edi
               	movl	%edi, 0x60(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%ecx, %cs:-0xd0(%rbp)
               	cmpl	$0x0, 0x40(%rsp,%rax,4)
               	jge	<addr>
               	leaq	%cs:-0xd0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	vmovups	0x60(%rsp), %ymm1
               	vmovq	%xmm0, %rax
               	xorq	-0x40(%rbp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	vmovq	%xmm1, %rax
               	xorq	-0x40(%rbp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %r12
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x100(%rbp), %xmm14
               	vmovups	%xmm14, 0x1c0(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	%cs:-0xc8(%rbp), %rdi
               	movq	%rdi, %cs:0x1d0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	%rcx, -0xc8(%rbp)
               	cmpq	$0x0, 0x1c0(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xc8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	vmovups	0x1d0(%rsp), %xmm0
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x100(%rbp), %xmm14
               	vmovups	%xmm14, 0x1e0(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	-0xc0(%rbp), %rdi
               	movq	%rdi, 0x1f0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	%rcx, -0xc0(%rbp)
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x0, 0x1e0(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xc0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	vmovups	0x1f0(%rsp), %xmm1
               	vmovq	%xmm0, %rcx
               	xorq	-0x40(%rbp), %rcx
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x38(%rbp), %rax
               	orq	%rax, %rcx
               	movl	$0x1, %eax
               	testq	%rcx, %rcx
               	jne	<addr>
               	vmovq	%xmm1, %rax
               	xorq	-0x40(%rbp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %r12
               	jmp	<addr>
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x80(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	-0xb8(%rbp), %rdi
               	movq	%rdi, 0xa0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%rcx, -0xb8(%rbp)
               	cmpq	$0x0, 0x80(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xb8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	vmovups	0xa0(%rsp), %ymm0
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0xc0(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	-0xb0(%rbp), %rdi
               	movq	%rdi, 0xe0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%rcx, %cs:-0xb0(%rbp)
               	cmpq	$0x0, 0xc0(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xb0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	vmovups	0xe0(%rsp), %ymm1
               	vmovq	%xmm0, %rax
               	xorq	-0x40(%rbp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	vmovq	%xmm1, %rax
               	xorq	-0x40(%rbp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %r12
               	jmp	<addr>
               	vzeroupper
               	addq	$0x10, %r13
               	cmpl	$0x20, %r13d
               	jle	<addr>
               	addq	$0x4, %rbx
               	cmpl	$0x8, %ebx
               	jle	<addr>
               	movl	$0x8, %eax
               	xorl	%ecx, %ecx
               	testq	%r12, %r12
               	cmoveq	%rcx, %rax
               	leaq	-0x180(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<check_lane_access>:
               	subq	$0x40, %rsp
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	movswq	%cx, %rdx
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	movswq	%cx, %rcx
               	movabsq	$-0xffff0001, %r11      # imm = 0xFFFFFFFF0000FFFF
               	andq	%r11, %rdx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rdx
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	movswq	%cx, %rcx
               	movabsq	$-0xffff00000001, %r11  # imm = 0xFFFF0000FFFFFFFF
               	andq	%r11, %rdx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	movswq	%cx, %rsi
               	movabsq	$0xffffffffffff, %rcx   # imm = 0xFFFFFFFFFFFF
               	andq	%rdx, %rcx
               	shlq	$0x30, %rsi
               	orq	%rsi, %rcx
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %edx # imm = 0x4F6CDD1D
               	movswq	%dx, %rsi
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %edx # imm = 0x4F6CDD1D
               	movswq	%dx, %rdx
               	movabsq	$-0xffff0001, %r11      # imm = 0xFFFFFFFF0000FFFF
               	andq	%r11, %rsi
               	shlq	$0x10, %rdx
               	orq	%rdx, %rsi
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %edx # imm = 0x4F6CDD1D
               	movswq	%dx, %rdx
               	movabsq	$-0xffff00000001, %r11  # imm = 0xFFFF0000FFFFFFFF
               	andq	%r11, %rsi
               	shlq	$0x20, %rdx
               	orq	%rdx, %rsi
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %edx # imm = 0x4F6CDD1D
               	movswq	%dx, %rdi
               	movabsq	$0xffffffffffff, %rdx   # imm = 0xFFFFFFFFFFFF
               	andq	%rsi, %rdx
               	shlq	$0x30, %rdi
               	orq	%rdi, %rdx
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	imull	$0x4f6cdd1d, %eax, %esi # imm = 0x4F6CDD1D
               	movswq	%si, %rdi
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	imull	$0x4f6cdd1d, %eax, %esi # imm = 0x4F6CDD1D
               	movswq	%si, %rsi
               	movabsq	$-0xffff0001, %r11      # imm = 0xFFFFFFFF0000FFFF
               	andq	%r11, %rdi
               	shlq	$0x10, %rsi
               	orq	%rsi, %rdi
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	imull	$0x4f6cdd1d, %eax, %esi # imm = 0x4F6CDD1D
               	movswq	%si, %rsi
               	movabsq	$-0xffff00000001, %r11  # imm = 0xFFFF0000FFFFFFFF
               	andq	%r11, %rdi
               	shlq	$0x20, %rsi
               	orq	%rsi, %rdi
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	imull	$0x4f6cdd1d, %eax, %esi # imm = 0x4F6CDD1D
               	movswq	%si, %r8
               	movabsq	$0xffffffffffff, %rsi   # imm = 0xFFFFFFFFFFFF
               	andq	%rdi, %rsi
               	shlq	$0x30, %r8
               	orq	%r8, %rsi
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	imull	$0x4f6cdd1d, %eax, %edi # imm = 0x4F6CDD1D
               	movswq	%di, %r8
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	imull	$0x4f6cdd1d, %eax, %edi # imm = 0x4F6CDD1D
               	movswq	%di, %rdi
               	movabsq	$-0xffff0001, %r11      # imm = 0xFFFFFFFF0000FFFF
               	andq	%r11, %r8
               	shlq	$0x10, %rdi
               	orq	%rdi, %r8
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	imull	$0x4f6cdd1d, %eax, %edi # imm = 0x4F6CDD1D
               	movswq	%di, %rdi
               	movabsq	$-0xffff00000001, %r11  # imm = 0xFFFF0000FFFFFFFF
               	andq	%r11, %r8
               	shlq	$0x20, %rdi
               	orq	%rdi, %r8
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	imull	$0x4f6cdd1d, %eax, %edi # imm = 0x4F6CDD1D
               	movswq	%di, %r9
               	movabsq	$0xffffffffffff, %rdi   # imm = 0xFFFFFFFFFFFF
               	andq	%r8, %rdi
               	shlq	$0x30, %r9
               	orq	%r9, %rdi
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, 0x38(%rsp)
               	movswq	%cx, %rax
               	xorl	%r8d, %r8d
               	movq	%r8, %xmm0
               	vpinsrw	$0x0, %eax, %xmm0, %xmm0
               	movq	%rcx, %r8
               	shrq	$0x10, %r8
               	vpinsrw	$0x1, %r8d, %xmm0, %xmm0
               	movq	%rcx, %r8
               	shrq	$0x20, %r8
               	vpinsrw	$0x2, %r8d, %xmm0, %xmm0
               	movq	%rcx, %r8
               	shrq	$0x30, %r8
               	vpinsrw	$0x3, %r8d, %xmm0, %xmm0
               	movswq	%dx, %r8
               	movapd	%xmm0, %xmm1
               	vpinsrw	$0x4, %r8d, %xmm1, %xmm1
               	movq	%rdx, %r9
               	shrq	$0x10, %r9
               	vpinsrw	$0x5, %r9d, %xmm1, %xmm1
               	movq	%rdx, %r9
               	shrq	$0x20, %r9
               	vpinsrw	$0x6, %r9d, %xmm1, %xmm1
               	movq	%rdx, %r9
               	shrq	$0x30, %r9
               	movapd	%xmm1, %xmm3
               	vpinsrw	$0x7, %r9d, %xmm3, %xmm3
               	movswq	%si, %r9
               	xorl	%r10d, %r10d
               	movq	%r10, %xmm1
               	vpinsrw	$0x0, %r9d, %xmm1, %xmm1
               	movq	%rsi, %r10
               	shrq	$0x10, %r10
               	vpinsrw	$0x1, %r10d, %xmm1, %xmm1
               	movq	%rsi, %r10
               	shrq	$0x20, %r10
               	vpinsrw	$0x2, %r10d, %xmm1, %xmm1
               	movq	%rsi, %r10
               	shrq	$0x30, %r10
               	vpinsrw	$0x3, %r10d, %xmm1, %xmm1
               	movswq	%di, %r10
               	movapd	%xmm1, %xmm2
               	vpinsrw	$0x4, %r10d, %xmm2, %xmm2
               	movq	%rdi, %r11
               	shrq	$0x10, %r11
               	vpinsrw	$0x5, %r11d, %xmm2, %xmm2
               	movq	%rdi, %r11
               	shrq	$0x20, %r11
               	vpinsrw	$0x6, %r11d, %xmm2, %xmm2
               	movq	%rdi, %r11
               	shrq	$0x30, %r11
               	movswq	%r11w, %r11
               	movapd	%xmm2, %xmm4
               	vpinsrw	$0x7, %r11d, %xmm4, %xmm4
               	xorl	%ebx, %ebx
               	movq	%rbx, %xmm2
               	vpinsrw	$0x0, %eax, %xmm2, %xmm2
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	vpinsrw	$0x1, %eax, %xmm2, %xmm2
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	vpinsrw	$0x2, %eax, %xmm2, %xmm2
               	movq	%rcx, %rax
               	shrq	$0x30, %rax
               	vpinsrw	$0x3, %eax, %xmm2, %xmm2
               	movapd	%xmm2, %xmm5
               	vpinsrw	$0x4, %r8d, %xmm5, %xmm5
               	movq	%rdx, %rax
               	shrq	$0x10, %rax
               	vpinsrw	$0x5, %eax, %xmm5, %xmm5
               	movq	%rdx, %rax
               	shrq	$0x20, %rax
               	vpinsrw	$0x6, %eax, %xmm5, %xmm5
               	movq	%rdx, %rax
               	shrq	$0x30, %rax
               	movapd	%xmm5, %xmm7
               	vpinsrw	$0x7, %eax, %xmm7, %xmm7
               	xorl	%eax, %eax
               	movq	%rax, %xmm5
               	vpinsrw	$0x0, %r9d, %xmm5, %xmm5
               	movq	%rsi, %rax
               	shrq	$0x10, %rax
               	vpinsrw	$0x1, %eax, %xmm5, %xmm5
               	movq	%rsi, %rax
               	shrq	$0x20, %rax
               	vpinsrw	$0x2, %eax, %xmm5, %xmm5
               	movq	%rsi, %rax
               	shrq	$0x30, %rax
               	vpinsrw	$0x3, %eax, %xmm5, %xmm5
               	movapd	%xmm5, %xmm6
               	vpinsrw	$0x4, %r10d, %xmm6, %xmm6
               	movq	%rdi, %rax
               	shrq	$0x10, %rax
               	vpinsrw	$0x5, %eax, %xmm6, %xmm6
               	movq	%rdi, %rax
               	shrq	$0x20, %rax
               	vpinsrw	$0x6, %eax, %xmm6, %xmm6
               	vpinsrw	$0x7, %r11d, %xmm6, %xmm6
               	vmovq	%xmm0, %r8
               	xorq	%rcx, %r8
               	vpextrq	$0x1, %xmm3, %rax
               	xorq	%rdx, %rax
               	orq	%rax, %r8
               	vmovq	%xmm1, %rax
               	xorq	%rsi, %rax
               	orq	%rax, %r8
               	vpextrq	$0x1, %xmm4, %rax
               	xorq	%rdi, %rax
               	orq	%rax, %r8
               	movl	$0x1, %eax
               	testq	%r8, %r8
               	jne	<addr>
               	vmovq	%xmm2, %rax
               	xorq	%rcx, %rax
               	vpextrq	$0x1, %xmm7, %r8
               	xorq	%rdx, %r8
               	orq	%r8, %rax
               	vmovq	%xmm5, %r8
               	xorq	%rsi, %r8
               	orq	%r8, %rax
               	vpextrq	$0x1, %xmm6, %r8
               	xorq	%rdi, %r8
               	orq	%r8, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	movq	0x20(%rsp), %r8
               	vmovq	%r8, %xmm6
               	cmpq	0x20(%rsp), %r8
               	setne	%r8b
               	movzbq	%r8b, %r8
               	orq	%r8, %rax
               	movups	0x20(%rsp), %xmm2
               	movups	0x30(%rsp), %xmm5
               	vmovq	%xmm2, %r8
               	vpextrq	$0x1, %xmm2, %r9
               	vmovq	%xmm5, %r10
               	vpextrq	$0x1, %xmm5, %r11
               	vmovq	%xmm2, %rbx
               	xorq	%rbx, %r8
               	xorq	0x28(%rsp), %r9
               	orq	%r9, %r8
               	xorq	0x30(%rsp), %r10
               	orq	%r10, %r8
               	xorq	0x38(%rsp), %r11
               	orq	%r11, %r8
               	testq	%r8, %r8
               	setne	%r8b
               	movzbq	%r8b, %r8
               	orq	%r8, %rax
               	leaq	0x20(%rsp), %r10
               	movq	0x20(%rsp), %r8
               	movswq	%r8w, %r8
               	movabsq	$-0xffff0001, %r9       # imm = 0xFFFFFFFF0000FFFF
               	andq	%rdi, %r9
               	movq	%r8, %rdi
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	shlq	$0x10, %rdi
               	orq	%rdi, %r9
               	movapd	%xmm4, %xmm2
               	vpinsrw	$0x5, %r8d, %xmm2, %xmm2
               	vmovq	%xmm0, %rdi
               	xorq	%rcx, %rdi
               	vpextrq	$0x1, %xmm3, %rcx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rdi
               	vmovq	%xmm1, %rcx
               	xorq	%rsi, %rcx
               	orq	%rcx, %rdi
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	%r9, %rcx
               	orq	%rcx, %rdi
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	leaq	0x18(%rsp), %rcx
               	movl	(%r10), %r11d
               	movl	%r11d, (%rcx)
               	vmovd	%xmm6, %ecx
               	movslq	%ecx, %rcx
               	cmpl	0x20(%rsp), %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	addq	$0x40, %rsp
               	retq

<check_tests>:
               	subq	$0x60, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x40(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x41(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x42(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x43(%rsp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rdi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x60(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x61(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x62(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x63(%rsp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x2545f4914f6cdd1d, %r8 # imm = 0x2545F4914F6CDD1D
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%r8, %rax
               	shrq	$0x3e, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movzbq	0x60(%rsp,%rcx), %rdi
               	movzbq	0x40(%rsp,%rcx), %rax
               	notl	%eax
               	andl	$0xff, %eax
               	andl	%eax, %edi
               	movb	%dil, 0x60(%rsp,%rcx)
               	jmp	<addr>
               	xorl	%r13d, %r13d
               	leaq	0x40(%rsp), %rax
               	movq	%rax, 0x30(%rsp)
               	leaq	0x60(%rsp), %rax
               	movq	%rax, 0x38(%rsp)
               	vpcmpeqd	%ymm4, %ymm4, %ymm4
               	movq	%r13, %r14
               	movq	%r13, %rcx
               	andq	$0x1, %rcx
               	movq	0x30(%rsp,%rcx,8), %r11
               	movq	%r13, %rcx
               	sarq	%rcx
               	movq	0x30(%rsp,%rcx,8), %rbx
               	movl	$0x1, %ecx
               	xorl	%eax, %eax
               	movq	%rcx, %rdi
               	movzbq	(%r11,%rax), %rsi
               	movzbq	(%rbx,%rax), %r8
               	movl	%esi, %edx
               	andl	%r8d, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edi, %edx
               	andnl	%r8d, %esi, %esi
               	testl	%esi, %esi
               	sete	%sil
               	movzbq	%sil, %rsi
               	andl	%ecx, %esi
               	movzbq	0x1(%r11,%rax), %rcx
               	movzbq	0x1(%rbx,%rax), %rdi
               	movl	%ecx, %r8d
               	andl	%edi, %r8d
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edx
               	andnl	%edi, %ecx, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %esi
               	movzbq	0x2(%r11,%rax), %rcx
               	movzbq	0x2(%rbx,%rax), %rdi
               	movl	%ecx, %r8d
               	andl	%edi, %r8d
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edx
               	andnl	%edi, %ecx, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %esi
               	movzbq	0x3(%r11,%rax), %rcx
               	movzbq	0x3(%rbx,%rax), %r8
               	movl	%ecx, %edi
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	%edx, %edi
               	andnl	%r8d, %ecx, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%esi, %ecx
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%r11), %ymm1
               	vmovups	(%rbx), %ymm2
               	vpand	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	%edi, %eax
               	movl	$0x1, %eax
               	jne	<addr>
               	vpxor	%ymm4, %ymm1, %ymm0
               	vpand	%ymm2, %ymm0, %ymm0
               	vmovq	%xmm0, %rdx
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	cmpl	%ecx, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	vpand	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	je	<addr>
               	vpxor	%ymm4, %ymm1, %ymm0
               	vpand	%ymm2, %ymm0, %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rsi
               	orq	%rsi, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%edi, %edi
               	cmovneq	%rdx, %rcx
               	cmpl	%ecx, %eax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movl	$0x4, %r10d
               	movl	$0x10, %r9d
               	leaq	-0x1(%r10), %rbp
               	jmp	<addr>
               	orq	%rax, %r14
               	addl	$0x10, %r9d
               	cmpl	$0x20, %r9d
               	jg	<addr>
               	movl	$0x1, %edx
               	movq	%rbp, %rax
               	movq	%rdx, %rsi
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movzbq	(%r11,%rax), %rcx
               	movzbq	(%rbx,%rax), %rdi
               	movl	%ecx, %r8d
               	andl	%edi, %r8d
               	andl	$0x80, %r8d
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %esi
               	andnl	%edi, %ecx, %ecx
               	andl	$0x80, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %edx
               	addq	%r10, %rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	cmpl	$0x4, %r10d
               	jne	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %r9d
               	jne	<addr>
               	vmovups	(%r11), %xmm0
               	vmovups	(%rbx), %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %ecx
               	movslq	%ecx, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x1, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x2, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x3, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %edi
               	movslq	%edi, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	vpextrd	$0x1, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x2, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x3, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	movl	$0x1, %r8d
               	cmpl	%edx, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpl	%esi, %ecx
               	cmoveq	%rax, %r8
               	movl	$0x1, %eax
               	testq	%r8, %r8
               	jne	<addr>
               	xorl	%eax, %eax
               	testl	%edx, %edx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%esi, %esi
               	cmoveq	%rcx, %rax
               	cmpl	%eax, %edi
               	setne	%al
               	movzbq	%al, %rax
               	jmp	<addr>
               	cmpl	$0x4, %r10d
               	jne	<addr>
               	vmovups	(%r11), %ymm0
               	vmovups	(%rbx), %ymm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %ecx
               	movslq	%ecx, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x1, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x2, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x3, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x3, %xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x3, %xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %edi
               	movslq	%edi, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x3, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x3, %xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x3, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x3, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	vpextrd	$0x1, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x2, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x3, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrd	$0x3, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrd	$0x3, %xmm0, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %r9d
               	jne	<addr>
               	vmovups	(%r11), %xmm0
               	vmovups	(%rbx), %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrq	$0x1, %xmm0, %rax
               	vpextrq	$0x1, %xmm1, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r15
               	andnq	%r15, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	testl	%r8d, %r8d
               	sete	%dil
               	movzbq	%dil, %rdi
               	jmp	<addr>
               	vmovups	(%r11), %ymm0
               	vmovups	(%rbx), %ymm1
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrq	$0x1, %xmm0, %rax
               	vpextrq	$0x1, %xmm1, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrq	$0x1, %xmm2, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrq	$0x1, %xmm2, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrq	$0x1, %xmm2, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	vpextrq	$0x1, %xmm0, %r8
               	vpextrq	$0x1, %xmm1, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %r8
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	jmp	<addr>
               	addq	$0x4, %r10
               	cmpl	$0x8, %r10d
               	jle	<addr>
               	jmp	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	incq	%r13
               	cmpl	$0x4, %r13d
               	jl	<addr>
               	vzeroupper
               	movl	$0x40, %eax
               	xorl	%ecx, %ecx
               	testq	%r14, %r14
               	cmoveq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x60, %rsp
               	retq

<check_permutes_and_halves>:
               	subq	$0x58, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x40(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rcx
               	imull	$0x4f6cdd1d, %eax, %edi # imm = 0x4F6CDD1D
               	vmovd	%edi, %xmm0
               	movq	%rcx, <rip> # <addr>
               	imull	$0x4f6cdd1d, %ecx, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x44(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	imull	$0x4f6cdd1d, %eax, %r8d # imm = 0x4F6CDD1D
               	vmovaps	%xmm0, %xmm4
               	vpinsrd	$0x1, %r8d, %xmm4, %xmm4
               	movq	%rcx, <rip> # <addr>
               	imull	$0x4f6cdd1d, %ecx, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	imull	$0x4f6cdd1d, %eax, %r9d # imm = 0x4F6CDD1D
               	vmovaps	%xmm4, %xmm0
               	vpinsrd	$0x2, %r9d, %xmm0, %xmm0
               	movq	%rcx, <rip> # <addr>
               	imull	$0x4f6cdd1d, %ecx, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x4c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	imull	$0x4f6cdd1d, %eax, %r10d # imm = 0x4F6CDD1D
               	vmovaps	%xmm0, %xmm5
               	vpinsrd	$0x3, %r10d, %xmm5, %xmm5
               	vmovdqa	%xmm5, %xmm0
               	movq	%rcx, <rip> # <addr>
               	imull	$0x4f6cdd1d, %ecx, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x50(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rcx
               	imull	$0x4f6cdd1d, %eax, %r11d # imm = 0x4F6CDD1D
               	vmovd	%r11d, %xmm1
               	movq	%rcx, <rip> # <addr>
               	imull	$0x4f6cdd1d, %ecx, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x54(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rcx
               	imull	$0x4f6cdd1d, %eax, %ebx # imm = 0x4F6CDD1D
               	vmovaps	%xmm1, %xmm6
               	vpinsrd	$0x1, %ebx, %xmm6, %xmm6
               	movq	%rcx, <rip> # <addr>
               	imull	$0x4f6cdd1d, %ecx, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rcx
               	imull	$0x4f6cdd1d, %eax, %ebp # imm = 0x4F6CDD1D
               	vmovaps	%xmm6, %xmm1
               	vpinsrd	$0x2, %ebp, %xmm1, %xmm1
               	movq	%rcx, <rip> # <addr>
               	imull	$0x4f6cdd1d, %ecx, %eax # imm = 0x4F6CDD1D
               	movl	%eax, 0x5c(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%r9, %rdx
               	andq	$0x3, %rdx
               	movl	0x40(%rsp,%rdx,4), %ecx
               	movq	%r10, %rsi
               	andq	$0x3, %rsi
               	movl	0x40(%rsp,%rsi,4), %edx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rdi, %rsi
               	andq	$0x3, %rsi
               	movl	0x40(%rsp,%rsi,4), %edx
               	movq	%r8, %r14
               	andq	$0x3, %r14
               	movl	0x40(%rsp,%r14,4), %esi
               	shlq	$0x20, %rsi
               	orq	%rsi, %rdx
               	imull	$0x4f6cdd1d, %eax, %r14d # imm = 0x4F6CDD1D
               	vmovaps	%xmm1, %xmm7
               	vpinsrd	$0x3, %r14d, %xmm7, %xmm7
               	vinserti128	$0x1, %xmm7, %ymm0, %ymm1
               	vmovups	0x40(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm3
               	vpermilps	%xmm3, %xmm2, %xmm2
               	vmovq	%xmm2, %rsi
               	xorq	%rdx, %rsi
               	vpextrq	$0x1, %xmm2, %rax
               	xorq	%rcx, %rax
               	orq	%rax, %rsi
               	vpermilps	%ymm1, %ymm0, %ymm2
               	vmovq	%xmm2, %rax
               	xorq	%rdx, %rax
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%rcx, %rdx
               	orq	%rdx, %rax
               	movq	%r11, %rcx
               	andq	$0x3, %rcx
               	orq	$0x4, %rcx
               	movl	0x40(%rsp,%rcx,4), %edx
               	movq	%rbx, %rcx
               	andq	$0x3, %rcx
               	orq	$0x4, %rcx
               	movl	0x40(%rsp,%rcx,4), %ecx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	movq	%rbp, %rcx
               	andq	$0x3, %rcx
               	orq	$0x4, %rcx
               	movl	0x40(%rsp,%rcx,4), %edx
               	movq	%r14, %rcx
               	andq	$0x3, %rcx
               	orq	$0x4, %rcx
               	movl	0x40(%rsp,%rcx,4), %ecx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rdx
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	testq	%rsi, %rsi
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rcx
               	leaq	0x60(%rsp), %rax
               	leaq	0x40(%rsp), %rdx
               	vmovups	(%rdx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm3
               	vroundps	$0x8, %ymm3, %ymm2
               	vmovq	%xmm2, %rax
               	movabsq	$-0x3fffffffc0000000, %rsi # imm = 0xC000000040000000
               	xorq	%rax, %rsi
               	vpextrq	$0x1, %xmm2, %rax
               	movq	%r10, 0x30(%rsp)
               	movabsq	$-0x4080000000000000, %r10 # imm = 0xBF80000000000000
               	xorq	%r10, %rax
               	orq	%rax, %rsi
               	vextracti128	$0x1, %ymm2, %xmm8
               	vmovq	%xmm8, %rax
               	movabsq	$0x7149f2ca40e00000, %r10 # imm = 0x7149F2CA40E00000
               	xorq	%r10, %rax
               	orq	%rax, %rsi
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rax
               	movabsq	$0x4b7fffffc0400000, %r10 # imm = 0x4B7FFFFFC0400000
               	xorq	%r10, %rax
               	orq	%rax, %rsi
               	vpextrq	$0x1, %xmm5, %rax
               	shrq	%rax
               	andq	$0x1, %rax
               	movq	0x60(%rsp,%rax,8), %r15
               	vmovq	%xmm4, %rax
               	shrq	%rax
               	andq	$0x1, %rax
               	movq	0x60(%rsp,%rax,8), %r13
               	vpermilpd	%ymm1, %ymm0, %ymm2
               	vmovq	%xmm2, %rax
               	xorq	%r13, %rax
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%r15, %rdx
               	orq	%rdx, %rax
               	vmovq	%xmm6, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdx
               	orq	$0x2, %rdx
               	movq	0x60(%rsp,%rdx,8), %r12
               	vextracti128	$0x1, %ymm2, %xmm4
               	vmovq	%xmm4, %rdx
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	vpextrq	$0x1, %xmm7, %rdx
               	shrq	%rdx
               	andq	$0x1, %rdx
               	orq	$0x2, %rdx
               	movq	0x60(%rsp,%rdx,8), %r12
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rcx
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm4
               	vpermilpd	%xmm4, %xmm2, %xmm2
               	vmovq	%xmm2, %rax
               	xorq	%r13, %rax
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%r15, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rcx
               	vpermq	$0x9c, %ymm0, %ymm2     # ymm2 = ymm0[0,3,1,2]
               	movq	0x40(%rsp), %rdx
               	vmovq	%xmm2, %rax
               	xorq	%rdx, %rax
               	movq	0x58(%rsp), %r15
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	%r15, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm2, %xmm4
               	vmovq	%xmm4, %rdx
               	xorq	0x48(%rsp), %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	0x50(%rsp), %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rcx
               	andq	$0x7, %rdi
               	movl	0x40(%rsp,%rdi,4), %edx
               	andq	$0x7, %r8
               	movl	0x40(%rsp,%r8,4), %eax
               	shlq	$0x20, %rax
               	orq	%rax, %rdx
               	vpermd	%ymm0, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	%rdx, %rax
               	andq	$0x7, %r9
               	movl	0x40(%rsp,%r9,4), %r8d
               	movq	0x30(%rsp), %r10
               	andq	$0x7, %r10
               	movl	0x40(%rsp,%r10,4), %edi
               	shlq	$0x20, %rdi
               	orq	%rdi, %r8
               	vpextrq	$0x1, %xmm0, %rdi
               	xorq	%r8, %rdi
               	orq	%rdi, %rax
               	andq	$0x7, %r11
               	movl	0x40(%rsp,%r11,4), %r8d
               	andq	$0x7, %rbx
               	movl	0x40(%rsp,%rbx,4), %edi
               	shlq	$0x20, %rdi
               	orq	%rdi, %r8
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rdi
               	xorq	%r8, %rdi
               	orq	%rdi, %rax
               	andq	$0x7, %rbp
               	movl	0x40(%rsp,%rbp,4), %edi
               	andq	$0x7, %r14
               	movl	0x40(%rsp,%r14,4), %edx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rdi
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	%rdi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rcx
               	vroundps	$0x1, %ymm3, %ymm0
               	vroundps	$0x2, %ymm3, %ymm1
               	movl	$0x1, %eax
               	testq	%rsi, %rsi
               	jne	<addr>
               	vmovq	%xmm0, %rdx
               	movabsq	$-0x3fbfffffc0000000, %r11 # imm = 0xC040000040000000
               	xorq	%r11, %rdx
               	vpextrq	$0x1, %xmm0, %rsi
               	movabsq	$-0x4080000000000000, %r11 # imm = 0xBF80000000000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rsi
               	movabsq	$0x7149f2ca40e00000, %r11 # imm = 0x7149F2CA40E00000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	movabsq	$0x4b7fffffc0800000, %r11 # imm = 0x4B7FFFFFC0800000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	vmovq	%xmm1, %rdx
               	movabsq	$-0x3fffffffbfc00000, %r11 # imm = 0xC000000040400000
               	xorq	%r11, %rdx
               	vpextrq	$0x1, %xmm1, %rsi
               	movabsq	$-0x7fffffffc0800000, %r11 # imm = 0x800000003F800000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rsi
               	movabsq	$0x7149f2ca40e00000, %r11 # imm = 0x7149F2CA40E00000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rsi
               	movabsq	$0x4b7fffffc0400000, %r11 # imm = 0x4B7FFFFFC0400000
               	xorq	%r11, %rsi
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	orq	%rcx, %rdx
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm1
               	vroundpd	$0x3, %ymm1, %ymm0
               	vroundpd	$0x2, %ymm1, %ymm2
               	vroundpd	$0x1, %ymm1, %ymm1
               	vmovq	%xmm0, %rcx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	xorq	%r11, %rcx
               	vpextrq	$0x1, %xmm0, %rsi
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rcx
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rsi
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rcx
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	movabsq	$0x4330000000000001, %r11 # imm = 0x4330000000000001
               	xorq	%r11, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vmovq	%xmm2, %rcx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	xorq	%r11, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	movabsq	$0x4000000000000000, %r11 # imm = 0x4000000000000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rcx
               	vextracti128	$0x1, %ymm2, %xmm0
               	vmovq	%xmm0, %rsi
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	xorq	%r11, %rsi
               	orq	%rsi, %rcx
               	vextracti128	$0x1, %ymm2, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	movabsq	$0x4330000000000001, %r11 # imm = 0x4330000000000001
               	xorq	%r11, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vmovq	%xmm1, %rax
               	movabsq	$-0x4010000000000000, %r11 # imm = 0xBFF0000000000000
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	movabsq	$0x3ff0000000000000, %r11 # imm = 0x3FF0000000000000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rcx
               	movabsq	$-0x4010000000000000, %r11 # imm = 0xBFF0000000000000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	movabsq	$0x4330000000000001, %r11 # imm = 0x4330000000000001
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	vzeroupper
               	orq	%rdx, %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm0
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm1
               	vdpps	$0xb5, %ymm1, %ymm0, %ymm0
               	vmovq	%xmm0, %rcx
               	xorq	$0x41e00000, %rcx       # imm = 0x41E00000
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	$0x41e00000, %rdx       # imm = 0x41E00000
               	orq	%rdx, %rcx
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rdx
               	orq	%rdx, %rcx
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x58, %rsp
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>
               	vzeroupper
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>

<main>:
               	subq	$0xb8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ecx, %ecx
               	movabsq	$0x2545f4914f6cdd1d, %rdx # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %rsi # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, (%rsi,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x1(%rsi,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x2(%rsi,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x3(%rsi,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x400, %ecx            # imm = 0x400
               	jl	<addr>
               	xorl	%ebx, %ebx
               	leaq	0x80(%rsp), %rax
               	leaq	0x10(%rax), %r14
               	movq	%rbx, %rbp
               	xorl	%edi, %edi
               	callq	<addr>
               	orl	%eax, %ebp
               	movl	$0x1, %edi
               	callq	<addr>
               	orl	%eax, %ebp
               	callq	<addr>
               	orl	%eax, %ebp
               	callq	<addr>
               	movl	%ebp, %r15d
               	orl	%eax, %r15d
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x40(%rsp,%rax)
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x41(%rsp,%rax)
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x42(%rsp,%rax)
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x43(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x60(%rsp,%rax)
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x61(%rsp,%rax)
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x62(%rsp,%rax)
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x63(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	leaq	0x80(%rsp), %rax
               	leaq	0x60(%rsp), %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x40(%rsp), %rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%r14)
               	vmovups	0x63(%rsp), %xmm0
               	vmovups	0x41(%rsp), %xmm1
               	vmovq	%xmm0, %r9
               	vmovq	%r9, %xmm2
               	vpextrq	$0x1, %xmm0, %r10
               	vmovaps	%xmm2, %xmm0
               	vmovaps	%xmm0, %xmm2
               	vpinsrq	$0x1, %r10, %xmm2, %xmm2
               	vmovdqa	%xmm2, %xmm0
               	vmovq	%xmm1, %r11
               	vmovq	%r11, %xmm3
               	vpextrq	$0x1, %xmm1, %rbp
               	vmovaps	%xmm3, %xmm1
               	vmovaps	%xmm1, %xmm3
               	vpinsrq	$0x1, %rbp, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm0, %ymm5
               	movq	0x63(%rsp), %rdx
               	movq	0x6b(%rsp), %rsi
               	movq	0x41(%rsp), %rdi
               	movq	0x49(%rsp), %r8
               	movq	%r9, %rax
               	xorq	%rdx, %rax
               	movq	%r10, %rcx
               	xorq	%rsi, %rcx
               	orq	%rcx, %rax
               	movq	%r11, %rcx
               	xorq	%rdi, %rcx
               	orq	%rcx, %rax
               	movq	%rbp, %rcx
               	xorq	%r8, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%r13b
               	movzbq	%r13b, %r13
               	vmovups	0x60(%rsp), %xmm1
               	vmovups	0x40(%rsp), %xmm4
               	vmovdqa	%xmm1, %xmm0
               	vinserti128	$0x1, %xmm4, %ymm0, %ymm0
               	vmovdqa	%xmm1, %xmm1
               	vinserti128	$0x1, %xmm4, %ymm1, %ymm1
               	vmovq	%xmm0, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm4
               	vmovq	%xmm4, %rcx
               	xorq	0x90(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x98(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	vmovq	%xmm1, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x88(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm4
               	vmovq	%xmm4, %rcx
               	xorq	0x90(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x98(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%r13, %rcx
               	leaq	0xa0(%rsp), %rax
               	movq	%r10, 0x38(%rsp)
               	movq	%r11, 0x30(%rsp)
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rax)
               	vmovups	%ymm14, 0x20(%rax)
               	leaq	0xa0(%rsp), %r13
               	vmovups	%xmm2, 0xa5(%rsp)
               	vmovaps	%xmm3, %xmm2
               	vmovups	%xmm2, 0xc1(%rsp)
               	xorq	%rdx, %r9
               	movq	0x38(%rsp), %r10
               	movq	%r10, %rax
               	xorq	%rsi, %rax
               	orq	%rax, %r9
               	movl	$0x1, %eax
               	movq	0x30(%rsp), %r11
               	testq	%r9, %r9
               	jne	<addr>
               	movq	%r11, %rax
               	xorq	%rdi, %rax
               	movq	%rbp, %r9
               	xorq	%r8, %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rcx, %rax
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%r13)
               	vmovups	%ymm14, 0x20(%r13)
               	vmovdqa	%xmm0, %xmm2
               	vmovups	%xmm2, 0xa0(%rsp)
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovups	%xmm3, 0xc0(%rsp)
               	vmovq	%xmm2, %r9
               	xorq	0x80(%rsp), %r9
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x88(%rsp), %rcx
               	orq	%rcx, %r9
               	movl	$0x1, %ecx
               	testq	%r9, %r9
               	jne	<addr>
               	vmovq	%xmm3, %rcx
               	xorq	0x90(%rsp), %rcx
               	vpextrq	$0x1, %xmm3, %r9
               	xorq	0x98(%rsp), %r9
               	orq	%r9, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rax, %rcx
               	leaq	0xa0(%rsp), %rax
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rax)
               	vmovups	%ymm14, 0x20(%rax)
               	vmovdqa	%xmm1, %xmm2
               	vmovups	%xmm2, 0xa0(%rsp)
               	vextracti128	$0x1, %ymm1, %xmm3
               	vmovups	%xmm3, 0xc0(%rsp)
               	vmovq	%xmm2, %r9
               	xorq	0x80(%rsp), %r9
               	vpextrq	$0x1, %xmm2, %rax
               	xorq	0x88(%rsp), %rax
               	orq	%rax, %r9
               	movl	$0x1, %eax
               	testq	%r9, %r9
               	jne	<addr>
               	vmovq	%xmm3, %rax
               	xorq	0x90(%rsp), %rax
               	vpextrq	$0x1, %xmm3, %r9
               	xorq	0x98(%rsp), %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	vmovups	%ymm5, 0x20(%rcx)
               	movq	<rip>, %rcx # <addr>
               	xorq	%rdx, %rcx
               	movq	<rip>, %r9 # <addr>
               	xorq	%rsi, %r9
               	orq	%r9, %rcx
               	movq	<rip>, %r9 # <addr>
               	xorq	%rdi, %r9
               	orq	%r9, %rcx
               	movq	<rip>, %r9 # <addr>
               	xorq	%r8, %r9
               	orq	%r9, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %r9 # <addr>
               	movq	<rip>, %r10 # <addr>
               	movq	<rip>, %r11 # <addr>
               	vmovups	0x80(%rsp), %ymm2
               	xorq	%rdx, %rcx
               	xorq	%rsi, %r9
               	orq	%r9, %rcx
               	xorq	%rdi, %r10
               	orq	%r10, %rcx
               	xorq	%r8, %r11
               	orq	%r11, %rcx
               	movl	$0x1, %edx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vmovq	%xmm2, %rcx
               	vmovq	%xmm2, %rdx
               	xorq	%rdx, %rcx
               	vpextrq	$0x1, %xmm2, %rdx
               	vpextrq	$0x1, %xmm2, %rsi
               	xorq	%rsi, %rdx
               	orq	%rdx, %rcx
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rdx
               	xorq	0x90(%rsp), %rdx
               	orq	%rdx, %rcx
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rdx
               	xorq	0x98(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	setne	%dl
               	movzbq	%dl, %rdx
               	orq	%rax, %rdx
               	leaq	<rip>, %rax # <addr>
               	vmovups	%ymm0, (%rax)
               	leaq	<rip>, %rax # <addr>
               	vmovups	%ymm1, (%rax)
               	vzeroupper
               	movq	<rip>, %rax # <addr>
               	movq	0x80(%rsp), %rsi
               	xorq	%rsi, %rax
               	movq	<rip>, %rcx # <addr>
               	movq	0x88(%rsp), %rdi
               	xorq	%rdi, %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	movq	0x90(%rsp), %r8
               	xorq	%r8, %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	movq	0x98(%rsp), %r9
               	xorq	%r9, %rcx
               	orq	%rcx, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	xorq	%rsi, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	%rdi, %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	%r8, %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	%r9, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rdx, %rcx
               	movl	$0x20, %eax
               	xorl	%edx, %edx
               	testq	%rcx, %rcx
               	cmoveq	%rdx, %rax
               	movl	%r15d, %ebp
               	orl	%eax, %ebp
               	callq	<addr>
               	orl	%eax, %ebp
               	callq	<addr>
               	orl	%eax, %ebp
               	incl	%ebx
               	cmpl	$0xc8, %ebx
               	jl	<addr>
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xb8, %rsp
               	retq
